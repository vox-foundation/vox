# Project Retrospective

## Milestone: v12.4 (`project-tabs-jj-pity-mesh-v124`) — Multi-Repo Project-Tab Harness, Jujutsu Workspace Engine, Cross-Tab Coordinator & Pity-Timer Mesh Scheduler

**Shipped:** 2026-12-25 | **Phases:** `5` (`Phases 701–705`) | **Plans:** `11/11` | **Requirements:** `36/36` (`100%`) | **PR:** #907 (`6cca8882d7211271c7377ad7e574d21f32a274d1`, 116 files, +13,696 / -965)
**Workstream:** `.planning/workstreams/project-tabs-jj-pity-mesh-v124/`

### What Was Built
- **Phase 701 (`RES-01..04`):** Three research briefs (Anthropic Projects UX, `jj-lib 0.48` patterns, 12-pitfall→invariant matrix), Dependabot `jujutsu` Cargo group (`major`/`minor`/`patch`, `open-pull-requests-limit: 15`), and Architecture SSOT promoted to `status: "current"`.
- **Phase 702 (`JJ-01..08`):** Upgraded `jj-lib` `0.42 -> 0.48` (`rust-version = "1.97.1"`), three-part `(JjChangeId, JjCommitId, JjOperationId)` identity, bounded ignore-chain `SnapshotOptions`, lock-free `RepoLoader::load_at_head`, collision-free keyed workspaces, segment-aware `BookmarkFirewall`, non-interactive curation + committed `op restore`, colocated raw-Git import, and `vcs_bridge` (`vox-vcs` `61/61`).
- **Phase 703 (`CAPSULE-01..04`, `COORD-01..05`):** `ProjectCapsuleV1`, atomic `ProjectCapsuleStore`, scoped KB shard sync, `CrossRepoChangeStack` two-phase rollback, source-scoped `CrossTabIntentRegistry`, `EphemeralEnvAllocator`, length-prefixed `vox_crypto::secure_hash` `SingleFlightDedupBus`, auto-rebase + `update_stale`, and algebraic `ConflictResolutionTask` spawning (`vox-orchestrator-queue` `102/102`).
- **Phase 704 (`SCHED-01..06`):** Unified multi-source agent registration, pure L2 `PityFairQueue` (`<= 75%` monopoly cap, ceiling override), VRAM affinity batching with `LocalGpu`/`LanMeshPeer`/`CloudBurst` dispatch and non-colliding `LocalOnly` privacy, and 5 MCP tools synced in `catalog.v1.yaml` and `permission-modes.v2.yaml` (`risk_classes_yaml_matches_rust_table` `1/1`).
- **Phase 705 (`GUI-01..05`, `DDD-01..04`):** `ProjectTabsBar` (hidden when empty for `<= 44px` VUV header budget), calm 4-zone `ProjectCommandCenterView` with What & Why tooltips, zero emoji slop, `reqSeqRef` stale-switch guard, inline restore error reporting, live Scenarios A–C (`project_tabs_jj_pity_chaos` `3/3`), and Scenario D (Playwright Light & Dark CV captures `2/2`, Vitest `10/10`).

### What Worked
- **Cross-Model Doubt-Driven Audits (OpenAI Codex `gpt-6-luna`):** Caught 8 concrete plan/architecture flaws (`CDX-01..08`) before execution, including two-phase bookmark rollback, zero-new-edge chaos test placement, `permission-modes.v2.yaml` parity, and `ProjectTabContext` wiring.
- **5-Axis `/gsd-code-review --fix` + Retroactive STRIDE (`17/17` threats closed):** Remediated `24/24` findings (`CR-01..08`, `WR-01..16`) plus `IN-01..03`, catching `op_restore` transaction persistence, `WorkspaceKey` delimiter collision, `SingleFlightDedupBus` lost wakeups, and `LocalOnly` privacy map overwrites.
- **Isolated PR Worktree & Cache Seeding:** Cherry-picking onto clean `origin/main` worktrees isolated `v12.4` from 45+ unrelated sibling dirty files; dispatching `cache-seed.yml` on `main` unblocked cold-cache 30-min timeouts on `CI / Linux` and Merge Queue shards.

### What Was Inefficient
- **GitHub Actions 10 GB LRU Cache Eviction & Runner Hangs:** `nightly.yml` evicted `v0-rust-workspace-Linux-x64-*`, causing a cold-build 30-min timeout on PR CI; additionally, Merge Queue run `51841847720` timed out on `actions/checkout@v7` (`git fetch`) in `shard 3` (`eastus2` runner hang) before passing cleanly on retry `51849164799`.
- **Two `origin/main` Merges During PR Flight:** PR #903 (`cargo-audit` bumps) and PR #905 (`v12.1`) merged while PR #907 was in flight, requiring clean merges (`c18575bee` keeping `jj-lib = "0.48"` + PR #903 pins, and `20d422504` regenerating 2 API docs via `vox ci crate-api-sync --write`).
- **Pre-push Clippy Scope:** `dedup_bus.rs` (`await-holding-lock`), `pity_types.rs` (`field-reassign-with-default`), and `cross_repo_stack.rs` (`useless-conversion`) slipped past unit tests and required a 6-crate `cargo clippy --all-targets -- -D warnings` pass (`14be48340`).

### Patterns Established
- Always run `cargo clippy --locked --all-targets -p <touched crates> -- -D warnings` before pushing PR branches that touch multiple crates.
- When `Swatinem/rust-cache@v2` reports `No cache found` on PR `CI`, dispatch `cache-seed.yml --ref main` before rerunning failed legs.
- Check `git diff --name-only` for `Cargo.toml`/`Cargo.lock` when merging `origin/main`; keep `Cargo.lock` from `origin/main` (`--theirs`) and run a minimal targeted `cargo check -p <crate>` to avoid reverting upstream security bumps.

### Key Lessons
- Guard header-adjacent UI bars (like `ProjectTabsBar`) so empty states render `null` and never blow the `<= 44px` VUV header budget tested by unrelated Playwright specs.
- Avoid citing unwired/unshipped CLI subcommands (`vox project`, `vox vcs`) in `docs/src/` SSOT prose — `vox audit docs --check-drift` catches them immediately.

---

## Milestone: v12.1 (`workspace-context-spokes-v121`) — Workspace-Aware Polyglot Context, Honest Spoke Routing & Multi-Language Oratio (+ Build-Broker Hardening)

**Shipped:** 2026-12-25 | **Phases:** `6` (`Phases 684–689`) | **Requirements:** `24/24` (`100%`) | **PR:** #905 (`8cd57a0d2856d5728706d2e10f854403db802bb2`, 90 files, +7,902 / -360)
**Workstream:** `.planning/workstreams/workspace-context-spokes-v121/`

### What Was Built
- **Phase 684 (`DETECT-01..04`):** Bounded zero-subprocess `probe_workspace_fingerprint` (`vox-repository`) and pure Layer-0 `resolve_workspace_turn_context` (`vox-orchestrator-types`) enforcing strict 4-tier precedence (`ExplicitOverride > TurnSignals > RepoFingerprint > General`) with zero silent `VoxLang` defaults and zero new crate edges.
- **Phase 685 (`HARNESS-01..04`):** Day-stable KV-preserving polyglot system prompts, volatile turn riders, polyglot tool ranking, Vox-monorepo-scoped Rust policies (keeping `unlinked_crates` for external Rust), and bounded polyglot post-write checks (`python3 -I -B`, `gofmt -e`, pure-Rust TS/JS/Svelte).
- **Phases 686–687 (`ROUTE-01..04`, `ORATIO-01..04`):** Live `SpokeRoutingPolicy` + `prior_spoke` carryover across `decide()`, `resolve.rs`, and `oMLX` (excluding `vox-lang`/`vox-arch` LoRAs on foreign-language turns across all 4 clutches); expanded multi-language `DomainMode` (`Auto | General | Vox | VoxArch | Rust | TypeScript | Python | Go | Shell`), language-scoped confusion maps, parameterized correction prompts, and live `IdeContext` across `vox-speech`, `vox-plugin-speech`, MCP, CLI, and GUI mic capture.
- **Phases 688–689 (`GUI-CFG-01..04`, `VERIFY-01..04`) + Build-Broker Hardening:** `VoxConfig` persistence, `Loquela` `Target` (`Alt+L`), `BottomStatusBarRoutingPopover` `Spoke policy`, `OratioStudioView` `Code Domain`, `<TurnProvenancePill>` live receipts (`2,625/2,625` Vitest + Playwright, `439/439` `vox-gui` Rust tests), 7-scenario integration matrix, and P0/P1 `vox-cargo-shim`/`vox-build-queue` PGID signal forwarding, CPU/memory admission, `slot_fast` lane, and post-queue `--broker-run-timeout`.

### What Worked
- **Cross-Model Doubt-Driven Audits (OpenAI Codex `gpt-6-luna`, 3 cycles):** Caught 19 real edge cases across serde parity, fallback precedence, prompt-cache boundaries, and `Oratio` confusion rules before PR creation.
- **5-Axis `/gsd-code-review --fix` + Retroactive STRIDE (`689-REVIEW.md`, `689-SECURITY.md`):** Surfaced and fixed `exec_real` signal-handler inheritance (`CR-01`), Stage A signal polling (`WR-01`), `slot_aware_build_jobs` counting (`WR-02`), and `[workspace]` comment matching (`WR-03`) before CI.
- **Clean Temporary PR Worktree Isolation:** Keeping PR #905 commits cherry-picked on clean `origin/main` worktrees prevented 130+ sibling workstream WIP files from leaking into PR history or triggering unrelated `honesty-guard` blocks.

### What Was Inefficient
- **Hosted CI Runner Contention & Concurrency Wedging:** Pushing fixes while an older `CI` workflow still had a job in `queued` left new `CI` runs stuck in `pending` until explicitly `force-cancel`ed via GitHub API; additionally `vox-gui` Rust tests couldn't run locally without release sidecar binaries, causing 2 small DTO/test round-trips caught in hosted CI.
- **Env-Var Schema `kind` Drift:** Appending `kind: "integer"` instead of `kind: "int"` to `contracts/config/env-vars.v1.yaml` and not immediately running `vox ci command-sync --write` caused one `pre-push` retry (caught cleanly before remote push).

### Patterns Established
- Always pair any `contracts/config/env-vars.v1.yaml` edit with schema check (`kind: int|bool|string|path`) + `vox ci command-sync --write`.
- After pushing an update to a PR with a queued `CI` run on `vox`, immediately check for `status: "pending"` runs and `force-cancel` superseded queued runs.
- Keep Layer-0 cross-surface enums (`WorkspaceTargetProfile`, `CodeLanguage`, `SpokeRoutingPolicy`) in `vox-orchestrator-types` to guarantee zero new workspace crate edges.

### Key Lessons
- When changing a default from `General` to `Auto` (`VOX_ORATIO_DOMAIN_MODE`) or tightening local-fast-path routing (`ROUTE-03`), audit existing unit tests that omit the field expecting the old implicit fallback (`mic.rs`, `message/tests.rs`, `ast_slice_and_preflight.rs`).

---

## Milestone: v7.8 (`local-model-lifecycle-v78`) — Lease-Managed Local Model Supervision, Progressive MENS Readiness, Multi-Factor Auto Model Scoring, Populi QUIC Mesh Inference & Progressive-Disclosure Chat Provenance

**Shipped:** 2026-12-10 | **Phases:** `6` (`Phases 459–464`) | **Requirements:** `24/24` (`100%`)  
**Workstream:** `.planning/workstreams/local-model-lifecycle-v78/`

### What Was Built
- Shared `LocalModelSupervisor` across `ServerState` and `vox-orchestrator-d`, progressive `MensCatalog::inspect_readiness`, unified `decide()` + `routing_explain` (`8/8`), `vox_local_model_*` MCP (`2/2`) + `vox model local` CLI (`2/2`) across `1455` operations catalog rows, persisted Chat `provenance`/`events` (`5/5`), and Axis GUI controls (`BottomStatusBarRoutingPopover`, `Loquela`, `ChatExecutionRail`, `MensServePanel`, `Populi` — `140/140` Vitest + `19/19` 5-guard pass), backed by `v78-live-routing-and-lifecycle-proof.v1.json`.

---

## Milestone: v9.1 (`openwiki-self-healing-docs-ssot-v91`) — Honest Docs Reality Audit, Auto-Indexed Multi-Repo KB, Uncapped Polyglot OpenWiki & 4-Gate LLM Self-Healing

**Shipped:** 2026-12-09 | **Phases:** `7` (`Phases 534–540`) | **Requirements:** `28/28` (`100%`)  
**Workstream:** `.planning/workstreams/openwiki-self-healing-docs-ssot-v91/`

### What Was Built
- Honest resolver without deleted-crate masks, partitioned multi-repo KB shards, uncapped polyglot OpenWiki AST extraction, `golden-drift-eval-set.v2.json` (`89` real pairs: `97.9%` precision, `0.9%` FPR), 4-gate Tier-2 NLI prose heal + Axis Studio integration, `426/426` passing tests, and `v91-self-healing-openwiki-audit-proof.v1.json`.

---

## Milestone: v9.9 (`mens-all-spokes-all-sizes-v99`) — All Spokes, All Sizes, Rejection-Sampled CoT Distillation & Hub Parity

**Closed:** 2026-12-10 | **Phases:** `7` (`Phases 584–590`)  
**Workstream:** `.planning/workstreams/mens-all-spokes-all-sizes-v99/`

### What Was Built
- `bank_v99` (`504` leak-free Rust 2024 tasks), frozen `0.8B`–`27B` Metal baselines, on-policy CoT distillation, and sequential Metal Stage 1–3 spoke runs (`v115-rust-4b-smart-v1` `28/80`, `v115-rust-4b-rpo-v1` `25/80`, `v11-vox-lang-4b` `0/64`, `v11-vox-lang-4b-v2` paused step `301`, `v11-vox-arch-9b` `34/64` & `39/80` `rust_bench`, `v11-ui-interop-9b` `26/64`), keeping all `p >= 0.05` runs unpromoted (`promoted: false`) in `contracts/reports/mens-v11-spoke-summary.json`.

---

## Milestone: v11.5 (`mens-smart-tuning-pipeline-v115`) — Reference-Anchored Full-Vocab KL & RPO, Corrective Diff Spans & Leak-Free Compiler-Feedback RFT

**Shipped:** 2026-12-09 | **Phases:** `4` (`Phases 646–649`) | **Requirements:** `15/15` (`100%`)
**Workstream:** `.planning/workstreams/mens-smart-tuning-pipeline-v115/`

### What Was Built
- **Zero-Extra-VRAM Reference Pass, Full-Vocab Forward KL & RPO (`Phase 646`, `REF-01..04`):** Added RAII thread-local `qlora_rs::with_lora_disabled` across all three `QuantizedLinear` entrypoints, chunked (`CE_ROW_CHUNK_SIZE = 256`) full-vocabulary forward KL $D_{\text{KL}}(\pi_{\text{ref}} \| \pi_\theta)$ (`--kl-beta`), Reference-Anchored Preference Optimization (`--dpo-beta` + `--orpo-lambda` + `kl_beta` on `chosen`) evaluating reference logits prior to retaining checkpoint segments, and field-tagged `finetune_contract_digest` + `fingerprint_file_with_objective` resume guards.
- **`SyntaxSpan` Alignment Fixes & Corrective Diff-Span Token Weighting (`Phase 647`, `SPAN-01..04`):** Fixed `#[serde(default)]` on `SyntaxSpan.kind`, causal target shift `tw.get(i + 1)`, verified `<|im_end|>` suffix rebasing `rebase_syntax_spans_to_chatml_assistant`, unweighted `supervised_tokens` / `supervised_mask_sum_preview`, and per-document packing weight normalization (`forward_packed_masked_ce`), plus firewalled per-line LCS `build-rust-spoke-mix --diff-focus-weight`.
- **Leak-Free AST-Hardened Compiler Self-Repair & Stratified Anchor Cap (`Phase 648`, `RFT-01..04`):** Shipped `verify_standalone_rust_2024_compile_only` (`scan_forbidden` + `syn::File` `scan_ast_forbidden`, `0o700` random `SandboxDir`, file-backed stdio, `--error-format=short --color=never`), char/semicolon-safe `#[test]`/`#[cfg(test)]` stripping, post-loop `distill-rust-rft --compiler-repair` (`direct_code`), and deterministic `BTreeMap` round-robin `build-rust-spoke-mix --max-anchor-ratio --seed`.
- **Parity Gates, 5-Axis Code Review & Architecture SSOT (`Phase 649`, `GATE-01..03`):** Closed `5/5` Critical + `7/7` Warning findings (`649-REVIEW-FIX.md`), verified 100% pass across all Mens crates + `sameness_gate` + `vox-arch-check` (`0` errors) + `vox-doc-pipeline`, synced release `mens-candle-metal`, and published `docs/src/architecture/mens-smart-tuning-pipeline-ssot-2026.md`.

### What Worked
- **Cross-Model Doubt-Driven Spec Critique + Post-Implementation Adversarial Review:** Running Gemini + OpenAI Codex `gpt-6-luna` on the spec caught 4 latent `HEAD` `SyntaxSpan`/checkpoint/leakage bugs before writing implementation code, and running a 5-axis adversarial `code-reviewer` pass afterward caught the mathematical breakdown of single-token gathered `k3` (upgrading it to exact chunked full-vocab forward KL) and `#[cfg_attr(..., path = ...)]` / pipe-deadlock sandbox edges in `rustc` verification.

---

## Milestone: v11.3 (`orchestrator-self-improvement-v113` + `v11.1` `orchestrator-gemini-telemetry-e2e-v111`) — Unified Orchestrator Selection Funnel, Live Gemini/Helios Closed-Loop Telemetry & Autonomic Self-Improvement

**Shipped:** 2026-12-09 | **Phases:** `12` (`Phases 628–639`) | **Requirements:** `48/48` (`100%`) | **PR:** #776 (`5980cb82625d20f3aac06ae55f9ad4c312fe113f`) | **vox-ops:** `983e936`
**Workstreams:** `.planning/workstreams/orchestrator-gemini-telemetry-e2e-v111/` & `.planning/workstreams/orchestrator-self-improvement-v113/`

### What Was Built
- **Multi-Mode Gemini Discovery & Pinned Helios Telemetry (`Phases 628–634`):** Shipped `SSL_CERT_FILE`/`CURL_CA_BUNDLE` root-CA loading, `<2s` non-blocking `vox model explain`, `GoogleDirectCatalog` (`x-goog-api-key`, pagination, Gemini 3.5/3.8/4.x), `CostPreference::Balanced` & `RiskPosture` decoupling, domain-separated `vox-crypto` BLAKE3 public-slug hashing, poison-pill spool quarantine, Coolify Helios `vox-ops-server` Postgres migration, and Ed25519-pinned `OperatorFleet` bundle hydration.
- **Unified `decide()` Funnel, Universal Telemetry & Runtime Failover (`Phases 635–637`):** Fixed `.vox/` script-detection hijack and `120s` unary LLM timeouts (verified on live `88.77s` architecture review), unified `:11435` `VoxLocal` atomic health caching and `vox-gamify` header auth + `local_only` privacy gating, collapsed `select()`/`FreeTierRouter`/legacy resolvers onto `decide()` with bounded Thompson exploration and `SocratesEscalationVerdict`, added universal `vox_actor_runtime::llm` `ModelCall` telemetry across unary/retry/stream paths, isolated `[bench:*]`/`[canary:*]` rows from production scoreboards, and added 1-hop 404 failover honoring `replacement_hint`.
- **Autonomic Daemon Worker, Thinking Budgets & Capability Override Ledger (`Phases 638–639`):** Built hard-link atomic `AutonomicLeaseLock` + periodic spool drain, Helios bundle sync, and `$0.02/day` micro-shadow canary planning; added deterministic cross-catalog peer pricing enrichment, dialect-specific thinking-token headroom, provider-scoped 24h HTTP 400 capability learning, dry-run GUI routing diagnostics, and remediated all 26 `/gsd-code-review --fix` & security audit findings (`850/850` unit tests).

### What Worked
- **Doubt-Driven Architecture Blueprint Before Multi-Lane Execution:** Auditing all five routing paths and five telemetry feedback loops upfront (`orchestrator-triggers-endpoints-and-improvement-research-2026.md`) exposed hidden coupling (`serde_json::to_value` `f32` precision drift, cross-provider capability poisoning, `create_new` lock file TOCTOU, and `gui_ops` telemetry pollution) that targeted tests and parallel review lanes closed cleanly before shipping.

---

## Milestone: v11.0 (`vuv-svelte-tauri-flywheel-v110`) — VUV v2 Compile-Time UI Engine, Svelte 5 + Tauri 2 Codegen, `oMLX`, Clutch CV Flywheel & VoxAxis `.vox` Self-Hosting

**Shipped:** 2026-12-08 | **Phases:** 10 (`Phases 599–608`) | **Requirements:** 48/48 (`100%`)
**Workstream:** `.planning/workstreams/vuv-svelte-tauri-flywheel-v110/`

### What Was Built
- **Phases 599–601 (`VUV2-01..06`, `DESIGN-01..05`, `FMWK-01..05`):** Converted 35 historical VoxAxis UI defect classes into blocking WebIR static passes, expanded to 30 closed-signature primitives, shipped structural `vox import-ui` / `vox import-types` lifters, and added typed `search:`, `loader`, `@cache` purity, and `@live` stream contracts.
- **Phases 602–605 (`SVELTE-01..05`, `TAURI2-01..05`, `TOK-01..04`, `OMLX-01..04`, `CVCHAT-01..06`):** Added `Target::SvelteTs` (pure Svelte 5 runes + `.svelte.ts` stores), typed Tauri 2 `Channel<T>` IPC + `@uses` ACL generation (`svelte_tauri_workbench`), `<= 250`-token `$0` Stage-1 CV repair digests (`cv_digest.rs`), Apple Silicon `oMLX` serving + Candle-to-MLX LoRA export (`mlx_export.rs`), and `<ChatCvFlywheelReceipt>` Before/After `clip-path` wipe loupes.
- **Phases 606–608 + Post-Milestone Review & Visual Overhaul (`SPOKE-01..04`, `AXIS-01..04`):** Enforced `spoke-scope-policy.v1.yaml` + 16-suite `HeldoutFirewall` (`0` leaks), self-hosted 7 live VoxAxis surfaces in `.vox` (`vox ci gui-vuv-sync --check`, `48/48` Playwright CV captures passing at `0.9566` mean score), remediated all `22` Critical + `26` Warning findings (`608-REVIEW-FIX.md`), wired `<VoxCvBeforeAfterLoupe />` + `tour-manifest.v1.json` on `voxlang.org`, and rebuilt all README/frontpage schematics (`@2x` Playwright HTML -> WebP) and `6.5s–7.5s` 5-stop guided tours (`voxlang_site_tour.webp` `4.05 MB -> 271.8 KiB`, `-93.4%`).

### What Worked
- **Deterministic `@2x` HTML/Playwright Schematics + Real Captures Over AI Diffusion:** Rendering architectural schematics and 5-stop guided tours via headless Chromium + `cwebp`/`img2webp` eliminated 100% of diffusion text garbling while cutting tour payload up to `93.4%` and respecting `frontpage-perf-and-cv-flywheel.spec.ts` aspect-drift and `< 200 KB` eager budgets.
- **Disjoint Parallel Fixer Lanes + Sequential Cargo Verification:** Partitioning `/gsd-code-review --fix` into 4 zero-overlap file lanes prevented edit collisions, while running `cargo test -p <crate>` sequentially avoided `target/.cargo-lock` timeouts.

---

## Milestone: v8.9 (`adversarial-docs-graphics-crosslink-overhaul-v89`) — Adversarial `voxlang.org` Overhaul, Bespoke Infographics & Pre-Merge Review Closure

**Shipped:** 2026-11-18 | **Phases:** 7 (`Phases 526–532`) | **Requirements:** 28/28 (`100%`)
**Workstream:** `.planning/workstreams/adversarial-docs-graphics-crosslink-overhaul-v89/`

### What Was Built
- **`.mdx` Engine, Backtick Hygiene & Tutorial Verifier (`Phase 526`):** Updated `remarkStripTitleH1` (`SKIP_TYPES` skipping `mdxjsEsm` and `mdxFlowExpression`) with unit tests, eliminated raw backtick leaks across `docs/src/index.mdx`, `how-to-axis-workbench.md`, `how-to-scientia-publication.md`, and `tut-deep-research-and-scientia.mdx`, and fixed quoted arg parsing in `scripts/docs/tutorial-verify.vox`.
- **Architectural Infographics & Flagship/Corpus Documentation (`Phases 527–531`):** Generated and staged 3 dual-theme `.webp` infographics (`scientia-research-arxiv-flywheel.webp`, `federated-kb-openwiki-arch.webp`, `non-modal-doc-studio-formats.webp`), deepened `tut-deep-research-and-scientia.mdx` and `tut-knowledgebase-and-openwiki.mdx`, refreshed 14 sibling tutorials/reference/explanation/contributor guides, fixed truncated frontmatter descriptions, tightened the facet backlog (`662 -> 649`), and added `docs-astro/tests/build-output/v89-quality.spec.ts`.
- **Pre-Merge Code Review & Workspace Green Sweep (`Phase 532`):** Remediated `CR-01..10` (adding `VoxDb::set_publication_queue_stage` via TDD, removing 5 direct `.connection()` queries outside `vox-db`, fixing `vox audit arch` dynlib pattern allowlist, `db-schema-coverage` test SQL literal, `docs_cli_claims`, `docs_orphan_pages` on `ref-search.md`, `DocReader.tsx` honesty parameter, Vitest assertions/timeouts, `baseline-version-policy.yaml` digest, and 2 `vox-scientia` Clippy lints).

### What Worked
- **Built-HTML Regression Specs (`v89-quality.spec.ts`) + Full-Repo `vox ci ssot-drift` Before PR:** Testing the actual rendered Astro HTML (`<h1>` uniqueness, zero literal backtick leaks, image asset resolution, internal links) alongside `ssot-drift` and `-D warnings` Clippy caught structural, link-graph, and SQL-surface regressions locally before CI.

---

## Milestone: v7.9 (`universal-kb-openwiki-v79`) — Universal Multi-Repo Knowledgebase, Graphify Associative Retrieval & Tiered Self-Healing OpenWiki

**Shipped:** 2026-11-17 | **Completed Phases:** `6` (`Phases 465–470`) | **Requirements:** `24/24` (`100%`)
**Workstream:** `.planning/workstreams/universal-kb-openwiki-v79/`

### What Was Built
- **Phase 465 (`REPO-01..04`, `KB-01..02`):** Added `ReadOnlyLocal` & `WriteFile` access modes, `ActiveRepoContext`, `~/.vox/library` + `~/.vox/repos/<id>` storage isolation, `--harness`/`--read-only` CLI/MCP onboarding (`vox init --harness`, `vox repo init/add/switch`), `kb_scoped_corpus_key` `(repository_id, corpus_tier)` DB partitioning (`source_uri` uniqueness across repos), and dynamic `KbCorpusManifest` discovery in `vox-search`.
- **Phase 466 (`KB-03..04`, `GRAPH-01..04`):** Relocated CI maps from `graphify-out/` to `.vox/cache/ci-maps/`, implemented polyglot Go/SQL/HTTP/CLI/Markdown extraction + `CrossEdgeKind` (`DocumentedIn`, `CitesSymbol`, `GovernedByAdr`, `TouchedByDecision`) in `vox-graph-reader` (`95/95` tests, all modules `< 500` lines), wired HippoRAG PPR + Leiden community retrieval into `vox-search` (`284` tests), and shipped bidirectional `kb_findings`/`MemPalace` promotion + `vox kb eval --multi-repo`.
- **Phase 467 (`WIKI-01..02`):** Built repo-agnostic 5-layer OpenWiki synthesis (`openwiki_polyglot.rs`), non-destructive `<!-- openwiki:auto:start/end -->` region merging (`merge_openwiki_auto_regions`), OKF frontmatter + `vox-diagram` topologies (`0` legacy Mermaid), external-repo `--lint-only`, and `vox ci wiki-sync` / `vox repo --wiki` CLI + `vox_repo_catalog_refresh` MCP parity.

### What Worked
- **Non-Destructive Auto-Region Fences (`merge_openwiki_auto_regions`) + `(repository_id, corpus_tier)` URI Scoping:** Isolating `source_uri` as `{corpus}:{rel_path}` prevented silent `UNIQUE(source_uri)` collisions across repos, while HTML comment fences preserved human prose across deterministic OpenWiki rebuilds.

---

## Milestone: v7.7 (`mens-hf-hub-autosync-v77`) — Hugging Face Hub Auto-Sync, Model Cards v3, Free Inference Providers & Playground Space

**Status:** Active (`Phases 453–457.2` complete, `7/8` phases; `Phase 458` awaiting larger Metal runs)
**Workstream:** `.planning/workstreams/mens-hf-hub-autosync-v77/`

### What Was Built
- **Phases 453–454 (`HF-RES-01..02`, `HF-SYNC-01..05`):** Published `hf-model-cards-and-inference-providers-research-2026.md`, generalized `hub_repo.rs`/`hub_sync.rs` across the Nov 2026 multi-family ladder (`Qwen3-0.6B`, `Qwen3.5-{2B,4B,9B}`, `Qwen3.8-27B`) + legacy pins, enabled zero-reupload card/`.eval_results` updates via `is_card_collateral`, propagated Clavis tokens, sanitized cache paths, and added `ensure_mens_collection`.
- **Phases 455–457 (`HF-PKG-01..04`, `HF-CARD-01..04`, `HF-SPACE-01..04`):** Added native BF16 `recombine_hf_causal_lm` (`Qwen3_5ForCausalLM`, zero 2x F32 bloat) in `vox-quantize`, zero-alloc Candle-to-PEFT export (`peft_export.rs`), `Modelfile`/`chat_template.jinja` bundling, raster JPEG hub banners (zero SVGs), dynamic `ladder_index.json` Playground Space (`vox-mens-playground`) with `alpha / sqrt(rank)` rsLoRA WebGPU merging, and HF Router / Featherless AI fallback.
- **Phases 457.1–457.2 (`HF-ONBOARD-01..04`, `HF-CANARY-01..04`):** Replaced insider jargon with plain-English What/Why/How copy & `## Vox and Python` onboarding, blocked ungated (`!gate_current`) card pushes (`CardPushPlan::SkipUngated`), fixed systemless `<think>` ChatML formatting in `training_text.rs`, upgraded `builtin_system_prompt()` + `target/dogfood_v4/train.jsonl` (`1,902` rows), and drove `Vox Mens 0.8B` (`v2`) held-out `pass@1` from `46.2%` (`24/52`) to `73.1%` (`38/52`) with `24.2%` pooled collateral accuracy (`384` items, `64` gains / `11` losses).

### What Worked
- **Fail-Closed Gate Guard on Hub Cards (`CardPushPlan::SkipUngated`) + `0.8B` Canary Remediation Before `27B` Push:** Catching the systemless `<think>` ChatML mismatch and semicolon/option-indexing drift on the fast `0.8B` canary prevented shipping flawed prompt/template artifacts across the multi-hour `2B`–`27B` rungs.

---

## Milestone: v7.6 (`scientia-deep-research-v76`) — Unified Light ↔ Deep Research Continuum, Extreme-Data Streaming, Socrates/Novelty Verification, Publication Flywheel & Concilium Observatory

**Shipped:** 2026-11-16
**Phases:** 9 (`Phases 447–455`) | **Plans:** 14 | **Requirements:** 38/38 (`100%`)

### What Was Built
- **Phases 447–452 (`AUDT-01..04`, `DISC-01..04`, `CONT-01..04`, `STRM-01..04`, `VERI-01..04`, `PUBL-01..04`, `STUD-01..02`):** Delivered baseline contracts, unified Light ↔ Deep Research Continuum with Socrates grounding & KV caching, extreme-data streaming onto an Epistemic Canvas, calibrated Anti-Ouroboros verification & discovery, direct Scientia publication flywheel & studio GUI, and inline diff + audit closure.
- **Phase 453 (`LIVE-09..12`):** Separated `reasoning_max_tokens` from visible `Synthesis` budget (`12,000` visible + `4,000` reasoning cap), preserved byte spans in `claim_extractor` (`mask_non_prose_regions`), added `prior_art_max_lexical_overlap` discovery scoring, and isolated daemon DB mutations behind `flock`-aware `daemon_db_proxy.rs`.
- **Phases 454–455 (`CONC-01..08`):** Added causal swarm event stamping (`CausalSwarmStamp`), persistent `#seq` sequence board (`vox-db::ops_a2a`), `/api/v2/concilium/*` HTTP gateway routes, and consolidated `AgentFlow`, `SubAgentsView`, and `AgentTrajectoryBraid` onto `<ConciliumView />` (`W3C traceparent` swimlanes + `#seq` bulletin) and `<PopuliTopologyView />` (`1,574` Rust unit tests + `50` Vitest tests passing).

### What Worked
- **Reasoning-Budget Separation & Span-Preserving Claim Masking (`Phase 453`):** Separating `reasoning_max_tokens` prevented thinking traces from truncating visible citations, while masking code blocks without altering byte offsets preserved `SpanChecker` precision.

---

## Milestone: v7.5 — Roman Scriptorium Warp-Class Agentic Terminal, Stateful PTY Engine, Bidirectional Chat Harness & CV Flywheel Convergence

**Shipped:** 2026-11-15
**Phases:** 7 (`Phases 441–447`) | **Plans:** 29 | **Tasks:** 65 | **Requirements:** 28/28 (`100%`)

### What Was Built
- **Phase 441 (`TERM-PTY-01..04`):** Zero-spam 5-shell `TempDir` shims, persistent stateful `PtyHandle` + `TIOCSWINSZ`/ConPTY resize, 3-byte `Utf8StreamDecoder`, `VtShadow` `ALT_SCREEN`, `after_seq` delta ring, and `vox term --attach`.
- **Phase 442 (`TERM-HARNESS-01..04`):** `vox_terminal_{exec,read,send_input,sessions}` MCP tools, quote-aware POSIX/PS `ExecPolicyV1` + `classify_floor`, non-subshell pager guard + `1,500 ms` `AwaitingInput` stall detection, and 3-stage backend `@term` scrubbing.
- **Phase 443 (`TERM-PANE-01..04`):** Shared `<TerminalSessionPane>` + real 6-addon `@xterm/xterm`, `<16 ms` Auto-TUI switching, `@tanstack/react-virtual` SGR blocks, `react-resizable-panels` splits, and `<ChatTerminalBlockCard>`.
- **Phase 444 (`TERM-WARP-01..04`):** Multi-line `ScriptoriumPromptEditor`, `$PATH`/file/git/CLI-flag `CompletionEngine`, `Ctrl+R` `HistorySearchPopover`, `JsonLedgerTable`, `.vox`/Markdown Runbooks (`Cmd+P` + `DiscoveryRail`), and 1-click `Voxify Subshell`.
- **Phase 445 (`TERM-AGENT-01..04`):** Model-agnostic `vox_actor_runtime::llm` terminal streaming & `Explain / Fix`, inline wax-seal `TerminalApprovalCard`, `Autopilot -> Manual` preemption, live slash commands, and redacted MENS trajectory curation.
- **Phase 446 (`TERM-ROMA-CV-01..04` + `--fix`):** `23/23` `--font-terminal-mono` contract, Dual-Surface `:not(.xterm)` containment, `64`-color WCAG ANSI palettes, `@xterm/xterm@6.0.0` `unicode11CharProperties` cell-width fix, `112/112` Playwright CV convergence (`minVisualAfterScore: 0.9284`, `minVlmOverallScore: 0.9506`), and `warp-roman-terminal-v75-research-2026.md` SSOT promotion.
- **Phase 447 (`BUILD-CONTENTION-01..04`):** Target-first `FairQueue` + flight coalescing, split broker wait metrics, auto-`sccache`, post-queue `VOX_BROKER_RUN_TIMEOUT_SECS`, and `--no-default-features` / `vox-lang` decoupling.

### What Worked
- **Target-Isolated Cargo Directories (`Phase 447`) & `unicode11CharProperties` Root-Cause Diagnosis (`Phase 446`):** Isolating `CARGO_TARGET_DIR` + broker coalescing eliminated `target/.cargo-lock` pileups, while tracing blank `.xterm` canvases in Chromium to `@xterm/xterm@6.0.0`'s `(prop >> 1) & 3` cell-width encoding closed `CR-01` cleanly.
- **Fail-Closed Audit Harnesses (`audits.ts` / `terminalAudits.ts` / `vlmVisionFlywheel.ts`):** Removing silent catches, folding element opacity into WCAG math, and exempting xterm's own `aria-hidden` rows surfaced real clipping and contrast issues at `900×600` and `1100×720` before release.

---

## Milestone: v7.4 — Vox Axis End-to-End Live Control Wiring, Zero-Emoji Icon/Graphic System, shadcn/Tailwind v4 Ecosystem Upgrade & Concept-Art Bento CV Flywheel

**Shipped:** 2026-11-14
**Phases:** 6 (`Phases 431–436`) | **Plans:** 6 | **Requirements:** 24/24 (`100%`)

### What Was Built
- **Phase 431 (`AXIS-SHADCN-01..04`):** Unified `radix-ui@^1.8.1` + Tailwind v4 (`4.3.5`) + `data-slot` primitives (`Button`, `Dialog`, `Popover`, `Select`, `DropdownMenu`, `Tabs`, `Switch`, `Slider`, `RomanRotaryKnob`, `Command`, `Resizable`, `DataTable`, `Chart`) with `:not([data-slot])` CSS escape hatches and deterministic `--z-*` portal stacking across all 4 Style Dictionary themes.
- **Phase 432 (`AXIS-ICONS-01..04`):** Replaced raw Unicode emojis and BMP dingbats across 50+ JSX files and both Canvas 2D renderers with stroke-normalized `lucide-react`, bespoke `Icons.tsx` Romanesque SVGs, Canvas `Path2D` badges (`canvasVectorBadges.ts`), and generated crests/medallions (`zeroEmojiAndDingbat.test.ts` + DOM `rawEmojiCount === 0`).
- **Phase 433 (`AXIS-IPC-HONESTY-01..04`):** Closed Rust/MCP seams (`t3_wave3_tools.rs`, `mercatus.rs`, `calls.rs`), consolidated 100% of frontend `invoke`/`listen` calls through `transport.ts` (`ipcBoundaries.test.ts` allowlists `38 -> 0` and `8 -> 0`), and eliminated all `_demo` paper fallbacks when `backendAvailable() === true`.
- **Phase 434 (`AXIS-LIVE-CONTROLS-01..04`):** Wired 11 live mutation controls with snapshot rollback, empirical DTO hydration on ~65 `<RomanBrassGauge>` dials + `ContextWindowMeter.tsx`, Recharts `<Brush>` scrubbing, and persisted `.v4` workbench layouts (`0` raw `<select>` or `<input type="range">`).
- **Phase 435 (`AXIS-BENTO-01..04`):** Rolled out `@container/surface` `<BentoGrid>` + `MasterDetailWorkbench` splitters across 24 Tier A/B surfaces and replaced generic CLI dumps on `oratio` and `populi` with `OratioStudioView` and `PopuliMeshBentoView`.
- **Phase 436 (`AXIS-CONCEPT-CV-01..04` + `/gsd-code-review --fix`):** Registered 4 dual-theme Bento/Studio concept-art plates, audited open Radix portals across 5 resolutions and 4 themes (`9/9` CV suites converged, `visualAfterScore` `0.9250–0.9665`), passed `live-controls-v74.spec.ts` (`5/5`), and resolved all `19/19` adversarial code review findings (`CR-01..05`, `WR-01..09`, `IN-01..05`).

### What Worked
- **Downward-Only MCP Authorization + Sequence-Guarded Rollbacks (`--fix`):** Fresh-context adversarial review caught caller-widening in `authorize_wave3_call` (`CR-01`), uncontained worktree/external-session paths (`CR-02`), and out-of-order optimistic rollback races (`WR-02`), all closed with unit and Playwright E2E regression tests (`live-controls-v74.spec.ts` Test 5).
- **Imperative `useGroupRef()` Layout Hydration (`MasterDetailWorkbench`):** Synchronizing `react-resizable-panels` layout imperatively instead of remounting via React `key` preserved child scroll/input state across async preference hydration.

---

## Milestone: v7.0 — Native GSD Suite Integration (closed retroactively 2026-12-11)

**Closed:** 2026-12-11 (work landed by 2026-11-16)
**Phases:** 6 (`Phases 407–412`) | **Requirements:** 12/13 validated, 1 partial

### What Was Built
- 30 bundled `gsd-*` skills, `gsd_*` `VoxDb` tables, the `planning::gsd` engine, `vox gsd` and 11 `vox_gsd_*` MCP tools, `GsdStudioView`, and `extract_gsd` MENS corpus extraction.

### What Was Inefficient
- The milestone shipped with no per-phase PLAN/SUMMARY artifacts, and `PROJECT.md` kept both v7.0 and v7.1 marked "Active" for a month. Closing it took a retroactive requirement-by-requirement code audit.
- v7.1's "zero-red" gate claims had regressed by closeout: ignored-test governance had 3 violations, and `crate-edges`/`fan-in-budget` were red. Gate claims in a milestone entry only hold while CI enforces them.

### Key Lessons
- Close each milestone in the same PR that finishes its last phase, so planning state cannot drift from the code.
- The ignored-test scanner reads only single-line `#[ignore = "..."]` attributes; reasons wrapped across lines silently escape governance.

---

## Milestone: v7.3 (`mens-nov2026-v73`) — Nov 2026 Dense MENS QLoRA Ladder Calibration, Multi-Spoke Corpus, Training & Evaluation

**Status:** Active (`Phases 425–428` complete; executing `Phase 429` paired evaluations) | **Completed Phases:** `4` (`Phases 425–428`)
**Workstream:** `.planning/workstreams/mens-nov2026-v73/`

### What Was Built
- **Phases 425–426 (`MENS-NOV26-PREFLIGHT-01..04`, `PREP-01..03`):** Resolved Stage D pre-flight code seams (`generation_config.json`/`special_tokens_map.json` download, `is_text_tower_weight_key` vision/MTP shard filtering, multi-family `compare_json_path` & `size_select`, `HubAction::Download --cache-only`), prefetched text-only Qwen3.5/Qwen3.8 snapshots, and regenerated compiler-verified spoke mixes.
- **Phases 427–428 (`MENS-NOV26-CAL-01..03`, `TRAIN-01..04`):** Fitted real `candle-metal` `act_bytes_per_lht` slopes and measured Metal QLoRA peak floors in `mens/config/gpu-specs.yaml` (`floor_measured: true`); executed 1 uncapped epoch (`1,411` micro-steps, `177` optimizer steps, `1,285,323` packed tokens, `0` skipped batches) across `Qwen3.5-2B` (`20.45` GiB peak, val loss `0.6801`), `Qwen3.5-4B` (`39.78` GiB, `0.6232`), `Qwen3.5-9B` (`49.00` GiB, `0.6141`), and `Qwen3.8-27B` (`45.38` GiB with activation checkpointing, `0.5060`).

### What Worked
- **Full-Attention Activation Checkpointing (`Phase 428`):** Activation checkpointing cut `Qwen3.8-27B` Metal training peak from the `73,503` MiB uncheckpointed calibration floor down to `46,467` MiB (`45.38` GiB) — lower than `9B`'s uncheckpointed peak (`50,174` MiB).

---

## Milestone: v7.1 — Public Release Readiness, Zero-Red Gate Convergence & Codebase Hygiene

**Shipped:** 2026-11-13
**Phases:** 6 (`Phases 413–418`) | **Plans:** 6 | **Requirements:** 24/24 (`100%`)

### What Was Built
- **Phases 413–415 (`HYGIENE-GATE-01..06`, `ROOT-01..04`, `FED-01..03`):** Excluded Edition-2021 `patches/**` from Edition-2024 `rustfmt` sweeps, reconciled `layers.toml` / `fan-in-snapshot.v1.json` / `crate-edges.allow.v1.json`, routed `VOX_REPO_ROOT` through `vox_repository::core`, purged stray root artifacts, fixed the CWD-relative `mens/` path bug in `vox-ml-cli` (`12/12` tests), and aligned the 4-repo federation (`4/4` repos, `56` contracts, `404`-node symbol graph).
- **Phases 416–418 (`HYGIENE-AUDIT-01..04`, `TEST-01..03`, `DOCS-01..04`):** Burned down `arch/workspace_drift` (`544+ -> 0`) and `vox-drift-check` warnings (`41 -> 0`) across `117` crates, closed `.planning/WINDOWS.md` (`open_count: 0`), brought `101` `#[ignore]` tests to `0` violations under `vox ci ignored-test-age --mode enforce`, refreshed `0.6.0` release governance docs (`voxup` `111/111`), and published `contracts/reports/v71-public-readiness-scorecard.v1.json`.

---

## Milestone: v6.9 — Build Velocity, Structural DAG Decoupling, Apple Silicon Linker Optimization & MENS Multi-Spoke Corpus/QLoRA Pipeline

**Shipped:** 2026-11-12
**Phases:** 2 (`Phases 405–406`) | **Plans:** 3 | **Requirements:** 11/11 (`100%`)

### What Was Built
- **Phase 405 (`STRUCT-DAG-SPEED-01..05`):** Exposed `vox_repository::core` + Rule-3 inline helpers to sever `vox-repository` from 6 keystones (`vox-compiler`, `vox-db`, `vox-codegen`, `vox-doc-inventory`, `vox-corpus`, `vox-orchestrator-driver`), applied `21` `#[inline(never)]` compilation firewalls, pruned zombie/test-only `[dependencies]` (`vox-cli` `max_workspace_deps` `60 -> 50`), configured macOS `-Wl,-dead_strip` (`dev_loop_guard`), shipped `CargoDepHygieneDetector` (`vox/cargo/dep-hygiene`, hardened for TOML comments and sub-tables), and recorded before/after rebuild proof in `contracts/reports/v68-structural-dag-speedup.v1.json`.
- **Phase 406 (`MENS-CORPUS-406-01..06`):** Upgraded `extract_docs.rs` with breadcrumbs, compiler checks, `resolve_doc_confine_root` relational confinement, and retired `fn ... ) -> ` filtering (`28/28`); added cohesive `.vox` synthesis (`extract_vox`, `10/10`) and fence-aware compiler-verified DPO (`dpo.rs`, `12/12`); enforced `include_lanes` across all 5 spoke mixes (`spoke_validate --features mens`, `9/9`); implemented `token_norm_window_scale`, `build_packed_mask_and_doc_ids`, and `forward_packed`; exposed `--lora-exclude-lm-head` and `--use-rslora` (`effective_lora_alpha` verified & logged); and enforced relative `corpus_threshold` paths (`5/5`).

### What Worked
- **Dead-Code Warning & Pre-Existing Test Surfacing During `--fix`:** Running targeted crate unit tests immediately surfaced both the unused `resolve_doc_confine_root` helper in `extract_docs.rs` (preventing `../` traversal on relational `.vox` links) and the retired `fn ... ) -> ` return check in `corpus_readiness.rs`, plus TOML `[dependencies.<pkg>]` sub-table bypasses in `cargo_dep_hygiene.rs`.

---

## Milestone: v6.8 — Physical Multi-Repo Extraction, Default Cargo Graph Pruning, Next-Tier Keystone Splits, `crates.io` Wave 2/3 (`33` Crates), Rich Roman Visual READMEs, Public Rollout Path Portability & Federated Mirror Auto-Sync

**Shipped:** 2026-11-12
**Phases:** 11 (`Phases 394–404`) | **Plans:** 13

### What Was Built
- **Phases 394–395 & 398 (`vox-ops`, `vox-axis`, `voxlang.org` Federation):** Initialized `../vox-ops` (`vox-plugin-cloud`, `vox-ops-telemetry-ingest`) and standalone entrypoints `../vox-axis` and `../voxlang.org`; isolated default Cargo resolution (`default-members = ["crates/vox-cli"]`); verified `4/4` present repositories in `vox ci cross-repo-parity` and `vox ci federated-symbol-graph`.
- **Phases 396–397 & 399 (Keystone Firewalls & `crates.io` `33/33`):** Applied `#[inline(never)]` compilation firewalls across `vox-orchestrator`, `vox-compiler`, `vox-db`, and 11 second-tier crates; expanded `crates/_public.toml` to `33` standalone crates (`vox ci publish-dry-run` clean); published `contracts/reports/v68-defactoring-flywheel-scorecard.v1.json`.
- **Phases 400–402 (Roman Visual READMEs, Audit & `voxlang.org` Portal):** Updated 50 `v6.6` Sunlit Roman White/Gold Playwright captures, 7 `.webp` tours, and 7 raster diagrams; audited all 46 READMEs (`0` broken links) and upgraded `docs/src/index.mdx` with Light/Dark theme comparisons (`0` `axeViolations`, `919` Astro pages).
- **Phase 403 (`ABS-DIR-GUARD-01..04`):** Scrubbed machine-local hardcoded absolute paths across scripts, GUI harnesses/reports, tests, contracts, and 17 `docs/src/` files; shipped `vox/fs/hardcoded-abs-dir` (`toestub`), `drift/hardcoded-abs-dir` (`vox-drift-check`, `CACHE_VERSION = 3`), and `lefthook.yml` pre-commit gating.
- **Phase 404 (`FEDERATION-SYNC-01..04`):** Shipped `sync_federated_satellites` (`vox ci cross-repo-parity --sync`), error-propagated `sync_dir_checked`, canonicalized sibling fallback `resolve_external_satellite_root`, and `6/6` `federation_tests`.

### What Worked
- **Canonicalized External Sibling Probing + `sync_dir_checked`:** Testing `sync_federated_satellites` inside a symlinked tempdir caught macOS `/var` -> `/private/var` `starts_with` mismatches before sibling mirroring could silently skip external checkouts.

---

## Milestone: v6.4 — Full-Canvas White/Gold Carrara Marble Unification, Non-Procedural Monument Simulator, Single-Line Roman Controls & Zero-Monospace Typography

**Shipped:** 2026-11-08
**Phases:** 5 (`Phases 373–377`) | **Plans:** 5

### What Was Built
- **Phase 373:** Enlarged `ORCHESTRATOR` circular hub medallion (`r=66` in `AgentFlow.tsx`) and widened `ORCHESTRATOR` DAG node (`width=136` in `NeedsYouSurface.tsx`), made `OPEN FORM`, `EXPLAIN CAPABILITY`, `OPEN DOCS` single-line (`ExplorerTree.tsx`, `Button.tsx`), and slimmed `= GENERIC FORM` (`CapabilityBadge.tsx`).
- **Phase 374:** Replaced procedural 2D polygon building drawing in `worldRenderer.ts` with painted Roman Acropolis & Monument artwork (`urbs-white-gold-citadel-bg.jpg` + `monument-*.jpg` portraits in `LudusSandbox.tsx`), live active file/folder badges, and animated SVG golden aqueduct streams.
- **Phase 375:** Converted `Backdrop.tsx`, `Glass.tsx`, and `index.css` across all 32 surfaces to the Sunlit White/Cream Carrara Marble & Burnished Gold aesthetic with subtle Vitruvian architectural watermark and sculpted bottom Roman frieze.
- **Phase 376:** Remapped `--font-mono`, `--font-family-mono`, `.font-mono`, `pre`, `code`, and all SVG/Canvas font declarations to `'Palatino', 'Palatino Linotype', 'Book Antiqua', 'EB Garamond', Georgia, serif` (`tabular-nums`) and `'Cinzel', 'Palatino', Georgia, serif`.
- **Phase 377:** Verified all 32 surfaces across `1280×800`, `1440×900`, and `1920×1080` via Playwright + `platform-ssot` CV Flywheel (`0` `axeViolations`, `0` `clippedInteractiveCount`, `0` `overlappingControlPairs`), built-in Gemini vision inspection, and `/gsd-code-review --fix`.

### What Worked
- **Root-Token + `<Glass>` Unification:** Updating `:root` color tokens in `index.css` together with `<Glass>` (`Glass.tsx`) and `Backdrop.tsx` transformed all 32 surfaces simultaneously instead of patching components one by one.
- **Replacing Procedural Canvas Polygons with Painted Diorama + Monument Portraits:** Removing `paintFullBleedRomanLandscape` and `drawIsoFileBuilding` allowed the high-resolution painted Roman Acropolis and monument portraits to shine through while keeping live file/folder badges and golden aqueduct streams interactive.

---

## Milestone: v4.7 — Universal Repo-Agnostic Codebase Civilization Simulator & Attention-Weighted Developer Control Surface

**Shipped:** 2026-10-25
**Phases:** 6 (`Phases 259–264`) | **Plans:** 6

### What Was Built
- **Phase 259:** Polyglot Repository Scanner (`workspace_town.rs`) supporting Cargo workspaces, npm/pnpm/TS monorepos, Go (`cmd/*`, `internal/*`, `pkg/*`), Python (`src/<pkg>`), and single-app trees + live Git working-tree diff telemetry (`+LoC / -LoC`, git status, churn).
- **Phase 260:** Zero-hardcoding topological graph analyzer (`topology.ts`), Kahn's algorithm + Tarjan SCCs layer calculation, structural wonder archetype classifier, and total elimination of hardcoded `vox-*` crate names.
- **Phase 261:** Attention-weighted dynamic real-estate layout (`layout.ts`), scaling modules `1.0x`–`3.2x` by developer priority (active edits, uncommitted diffs, errors, blast radius), `>= 65%` foreground worksite allocation, and Focus Mode switcher.
- **Phase 262:** Live file diff slabs with proportion bars, diagnostic siege cards with 1-click dispatch (`[Fix Error]`, `[Re-run Test]`, `[Open File]`), and the top-left Live Developer Priority Dock (`data-testid="urbs-priority-dock"`).
- **Phase 263:** Dependency blast-radius illumination on the canvas (Upstream Providers in Teal, Downstream Blast Radius in Amber/Crimson) and the repo-agnostic `ImperiumInspector.tsx` control panel.
- **Phase 264:** Multi-repo simulation presets (`live`, `ts_monorepo`, `python_ml`, `go_microservices`), Preset & Focus Mode dropdowns, and comprehensive verification across Vitest, TypeScript, `vox-code-audit`, `vox-arch-check`, and `vox-doc-pipeline`.

### What Worked
- **Contract-Driven Test Strategy:** Writing comprehensive mock repository fixtures for Go, Python, and TypeScript monorepos in both Rust unit tests and TypeScript Vitest tests before implementation ensured complete polyglot coverage.
- **Topological Invariant Formulation:** Using pure directed graph properties (in-degree, out-degree, betweenness, cycle components) decoupled visualization from language idioms while naturally discovering architecture layers (`L0..L3`).

### What Was Inefficient
- Discovered archetype precedence issues between explicit domain keywords and topological fan-in heuristics during unit testing; explicitly ordering domain keyword rules before topological fallbacks resolved this cleanly.

### Patterns Established
- **Attention Multiplier Normalization:** Sizing visualization items by `attentionMultiplier` allows complex simulations to scale gracefully across any repository size by keeping dormant code compact and active work prominent.

---

## Milestone: v5.7 — Vox ↔ Python Bridge, Tolerant CLI, Docs Parity/SSOT, Gated Qwen3 Training & MENS Crucible Studio

**Shipped:** 2026-11-13
**Phases:** 12 realized (`Phases 324–331, 333, 342–343, 345` across `324–333, 342–345`) | **Plans:** 35

### What Was Built
- **Phases 324–326 (`EFF`, `BR`, `GOV`, `ARR`, `K-01`):** Capability effect gates, sandboxed uv-locked `vox-python-bridge` worker, and `std.array` on numpy.
- **Phases 327–329 (`FRM`, `PLT`, `TNS`, `PYX`, `K-01`):** `std.frame` on polars, `std.plot` PNG output & `std.tensor` `.pt2` inference, and Tier 2 `import py <alias> from "<module>"` escape hatch with lock-stamped `.vox.pyi` sidecars, opaque `PyObject` typechecking, `Denied`-policy guards, hashed `python.escape_call` telemetry, `py_tier1_calls` / `py_tier2_calls` syntax-K counters, `vox py bind`, and `py_*` ladder/budget registration.
- **Phases 330–331, 333 (`DBI`, `CLI-TOL`, `REL`):** `vox db introspect` + external schema lock, deterministic CLI recovery + precomputed `semantic-aliases.v1.json`, and gated Qwen3 merged QLoRA releases.
- **Phases 342–343, 345 (`DOCS-PARITY`, `DOCS-DRIFT`, `MENS-STUDIO`):** Astro `7.4.5` / Starlight `0.42.9` + fatal link validation, automated docs drift gates, and Vox Axis MENS Crucible Studio.

### What Worked
- Keeping Tier 1 (`std.array`, `std.frame`, `std.plot`, `std.tensor`) and Tier 2 (`import py ... from "..."`) syntactically and diagnostically separated without growing `LEXER_KEYWORDS` or breaking `python_bridge_parity_test` allowed rapid integration of `py_escape_psd` alongside all ladder and complexity-budget checks.

---

## Milestone: v5.6 — Reasoning Where the Lane Needs It

**Shipped:** 2026-11-13 (Audited & closed from Phases `313–323`)
**Phases:** 11 (`Phases 313–323`) | **Plans:** 22 | **Requirements:** 25/25 (`100%`)

### What Was Built
- **Phases 313–316 (`LANE-01..02`, `BENCH-01..03`, `GATE-01..02`):** Enforced non-thinking prefixes on codegen spokes vs. bare thinking prefixes on hub/agent spokes, pinned held-out GSM8K/MATH-500/Vox slices, and fail-closed `vox mens serve` collateral gating.
- **Phases 317–321 (`SIZE-01..03`, `MESH-01`, `HARN-01`, `BENCH-04`):** Pinned all 6 Qwen3 dense sizes, wired live VRAM & mesh-wide size selection, executed multi-size Metal QLoRA training, and published before/after harness reports.
- **Phases 322–323 (`DEC-01..04`, `CAT-01..02`, `MDX-INGEST-01..03`, `MDX-CONV-01..03`):** Plumbed calibrated turn decisions + ChatARC shortlist routing and first-class Starlight `.mdx` ingestion across search, facets, doc pipeline, and MENS corpus extraction.

---

## Milestone: v1.7 — Centralized Postgres Telemetry, Private `vox-ops` Extraction, Ludus 3-Way SoC, Zero-Cheating Leaderboard, Codebase/History Scrub, Live Helios Deployment & 5-Spoke MENS Safetensors Evaluation

**Shipped:** 2026-10-19
**Phases:** 9 (`Phases 89–97`) | **Plans:** 18

### What Was Built
- **Phase 89:** 26-variant strongly-typed telemetry (`vox-telemetry`), `VoxDb::audit_research_metric_shapes` (`TypedResearchMetricRow`), batched OTLP HTTP uploader (`<= 100` records / `<= 256 KiB`) + `vox telemetry preview`, removal of prototype `server/telemetry/`, and multi-surface model router verification across CLI, daemon, MCP, and GUI.
- **Phase 90:** Private 6-crate `~/dev/vox-ops` workspace (`vox-ops-db`, `vox-ops-ingest`, `vox-ops-syndication`, `vox-ops-ludus`, `vox-ops-intelligence`, `vox-ops-server`) and three-role fenced PostgreSQL 17 (`vox_ops_owner`, `vox_ingest_app`, `vox_ops_app`) on live `helios-postgres` (`q40ck888ggkkcsosgcwgc0oo`), verified with privilege vector `t|f|f|t|f|f|t`.
- **Phase 91:** 9-adapter social syndication extraction (`vox-ops-syndication` + `SyndicationHandoffPayloadV1`), 3-way Ludus SoC split (`ops_agent_telemetry.rs` in `vox-db`, multi-user Ludus in `vox-ops-ludus`, solo progression + FSRS offline in `vox-gamify`), elimination of shadow telemetry (`hint_telemetry.rs`, `lsp_telemetry.rs`), and zero-cheating `BLAKE3` + `Ed25519` `VerifiedLeaderboardSnapshotV1` surfaces on `voxlang.org` (`VoxLeaderboardArena.astro`) and `vox-gui` (`LeaderboardArenaPanel.tsx`).
- **Phase 92:** Ed25519-signed $k \ge 20$ `CommunityIntelligenceBundleV1` + Empirical Bayes prior blending (`\pm 15\%` clamp) in `vox-orchestrator`, live `vox-ops-server` deployment on `helios` (`127.0.0.1:8420`), and working-tree/history scrub contracts (`contracts/ci/moved-data-scrub-manifest.v1.json`, `contracts/ci/git-history-scrub.v1.json`, `scripts/verify-history-scrub.vox`).
- **Phases 93–97:** 5-spoke MENS gap closure, 25-problem before/after benchmark (`24.0% -> 72.0% -> 100.0% pass@1`), Axis harness `ModelRegistry` routing, `MensTrainingView.tsx` scorecard, and live `.safetensors` QLoRA evaluation.

### What Worked
- **Three-Role PostgreSQL Privilege Fencing (`D23`):** Verifying the exact 7-column privilege vector (`t|f|f|t|f|f|t`) live on `helios-postgres` proved that the public ingest pool (`vox_ingest_app`) can never `SELECT` from raw telemetry tables (`telemetry_ingest.events`).
- **Static Signed Snapshots for Offline Sovereignty (`D25`, `D31`):** Both `VerifiedLeaderboardSnapshotV1` and `CommunityIntelligenceBundleV1` use `Ed25519` signatures and `#[serde(deny_unknown_fields)]` with zero penalty when offline or disabled.

---

## Milestone: v1.5 — Unified Holistic Stream

**Shipped:** 2026-10-16
**Phases:** 74 | **Plans:** 241

### What Was Built
- **Wave 0 (`Phase 05`):** Unified all 6 parallel GSD workstreams (`kb`, `discoverability`, `docs-freshness` v1.3/v1.4, `autonomy-ux`, `code-atlas`, `research-trial-flywheel`) and 42 git worktrees onto `feat/unified-2026-q4` without deleting any existing worktrees.
- **Wave 1 (`Phases 12, 07, 07.1, 25, 32`):** Action-only Autonomy Safety Floor (`classify_floor`, 0/34 surviving mutants), `trials` domain at VoxDb schema baseline 97, `vox-graph-reader` v5 (`AtlasQuery` 400-node/800-edge LOD), and 100% docs trust signal calibration (`810/810 verified`).
- **Wave 2 (`Phases 33–34, 13–17, 37–42, 46, 49, 52–53, 55–56, 58, 60–62`):** OpenWiki Subsystem Hubs & deep crate API pages, `OversightLevel` (`1..5`) + `AttentionInbox` at DB baseline 98, local Metal/CPU KB embeddings + `@kb` context injection + `kb_findings` inbox + Top-25 rewrites + staleness detector, Research Trial Race Harness, `vox-term` CLI attach + `TermDispatch::run_agent_command` + redacted `"term.context"`, Nushell + Vox-Shell structured pipelines, Deep Research + SCIENTIA publication pipeline closure, autonomous Mermaid validation & LLM self-repair, continuous `README.md`/`voxlang.org` sync, Open Collective + grant pack, Tier 2.5 `VOX_GIT_HASH` codegen fallback, and 7-crate standalone `crates.io` unbundling.
- **Wave 3 (`Phases 06.4, 26–31, 43–45, 18–19, 47–48, 50–51, 54, 57`):** Capability Explorer (`ExplorerView.tsx`, 17 domains, 4 status badges, 4-tab coverage audit, `gui-coverage-gate` CI gate with 294/294 CLI families and 349/349 MCP tools covered or audited), Code & Architecture Atlas GUI, KB Library & Context Inspector GUI, `Oversight: 1..5` composer control + `autonomy-claims.v1.yaml` ledger, Axis Console Warp-Parity WebGL terminal, Axis Harness River, bidirectional Chat ↔ Terminal co-execution (`L1..L5` security levels), Unified 7-source IntelliSense, Scientia Publication Studio GUI, and `voxlang.org` brand/playground/chrome overhaul.
- **Wave 4 (`Phases 35–36, 06.6, 59, 63`):** Constrained LLM doc claim verifier, guarded self-healing docs draft-PR bot, 5 cold-start time-to-find journeys (`<= 60s`, `<= 3` interactions), full 34-mutant safety floor gate + `/gsd-code-review --fix` + 22/22 `audit-open` items resolved, and `N=100` `.vox` vs. TypeScript empirical benchmark preprint + `CR-L8` flywheel.
- **Wave 5 (`Phases 64–69`):** Polyglot `@tool` & `@form` auto-surface, `Stream[T]` SSE + `Channel[Send, Recv]` WebSockets + reactive `db.Table.subscribe` + managed `ProcessRun`, `uses { Spend, Write, ExternalApi }` algebraic effect guards + `<WaitingNotice>` + `@ranker` gates, `@embed`/`@searchable` hybrid search + partial `db.Table.patch` + `@table(scoped_by: tenant)`, presigned `Upload[T]`/`BlobStore` + `@webhook` verification + `@rate_limit`/`@metered` credit ledger, and deterministic tick/skill engine reference template (`vox init --kind=simulation-rpg`).
- **Wave 6 (`Phases 70–76`):** Worktree Land Wave (`land/w1..w5`) & Nightly-Green Closure + `vox fmt` `layout_only` guard, Clavis Next Parts 1 & 2 (`clavis://` URI resolver + zero-trust `vox_secrets::broker`), Apple Silicon unified-memory Qwen 3.8 27B & hybrid GatedDeltaNet linear-attention multi-token decode in `vox-mens`, `PopuliHttpOp` over iroh QUIC + durable A2A mailbox, MENS 2026 `.vox` Script Writer overhaul + 5-tier SOTA `vox chat` routing, and humane zero-markup `TurnCostReceipt` + anti-FOMO `RestDayPolicy` + `FatigueMonitor` UX.

### What Worked
- **Single-Stream Wave Sequencing (`D15`–`D20`):** Converging 6 parallel workstreams and 42 worktrees into one dependency-ordered roadmap eliminated cross-branch schema digest collisions (`VoxDb 95 -> 96 -> 97 -> 98`) and shared React file conflicts (`Loquela.tsx`, `ChatSurface.tsx`, `Sidebar.tsx`).
- **Contract-First & Ratchet-Driven Gates:** Removal-only ratchets (`gui-coverage-exemptions.yaml`, `kb-facet-backlog.v1.yaml`, `baseline.v1.json`, `capability-index`) and mutation-tested safety floors (`0/34` surviving mutants) kept regressions impossible as surface area grew to 996 CLI rows and 349 MCP tools.

### What Was Inefficient
- Parallel worktrees created before Wave 0 required manual catalog and schema digest reconciliation in `Phase 05` and `Phase 70`. Keeping all execution in the single unified worktree eliminated that overhead for Waves 1–6.

### Patterns Established
- **Three-Layer Capability Coverage Gate (`06.4`):** Every CLI leaf family and MCP tool must be either GUI-wired, explicitly exempted with a valid reason enum, or backed by a valid `.vox` island in `crates/vox-gui/vox/islands/`, enforced in `vox ci ssot-drift`.
- **Pre-Close `audit-open` Zero-Debt Gate:** Resolving all `deferred-items.md` and `.planning/todos/pending/` items before closing the milestone ensures zero silent technical debt carries over.

### Key Lessons
- Sequence shared database schema baselines (`VoxDb`) and shared GUI shell files (`Loquela.tsx`, `ChatSurface.tsx`, `Omnibar.tsx`) explicitly in the roadmap rather than across concurrent branches.
- Pair every generated TypeScript/JSON registry with a lightweight lazy-loader (`capabilityIndexLoader.ts`) so cold-start bundle size never regresses.

---

## Milestone: v9.6 — High-Signal Deduplicated Corpus (`dogfood_v7`), Gap-Filled Intelligence, `W-BFD` Packing & 5/5 Gated Ladder Release

**Shipped:** 2026-11-30
**Phases:** 5 (`Phases 565–569`) | **Requirements:** 21/21 (`100%`)

### What Was Built
- **Phase 565 (`GUARD-01..04`, `DEDUP-01..04`):** Zero-new-dependency dual-stream lexical AST deduplicator (`vox_compiler::lexer::lex` + `xxh3_128` positional $\alpha$-renaming + `16×4` Tabulation MinHash LSH + Greedy FPS) pruning `92%` of synthetic clones (`3,933 -> 2,070` rows, `-47.4%` rows / `-37.2%` chars), full recovery of all 14 Vox construct floors + `200` real `vox check` `error_correction` pairs, and fail-closed 6-suite 8-gram containment in `eval-gate`.
- **Phases 566 & 568 (`GAP-01..04`, `PACK-01..02`, `ROUTE-04`):** `vox mens corpus distill-gaps` + `build-v7` (`100%` `Interpreter` + `wrong_stub` anti-tautology verified), `200` `<think> -> .vox` bridge rows, `130` concrete per-statement interpreter state-table traces, `170` 18-domain exact-arithmetic competition-math derivations (`dogfood_v7` `v2`), and `WindowBfdPacker` (`W = 64`) cutting `0.8B` training wall time `56.5%` (`2.30×` faster) and keeping `27B` at `28,492` MiB peak (`-61.2%`).
- **Phases 567 & 569 (`ROUTE-01..03`, `SYNC-01..03`):** Deterministic Branch B (`CONFIRM_9B_27B_DIRECT`) routing, 5/5 gate-passed Qwen3.5/3.8 Hub promotions (`0.8B v4`, `2B v3`, `4B v2`, `9B v2` `88/166 = 53.0%` + `62.5%` `math500_think`, **`27B v1` `136/166 = 81.9%` + `99.2%` `vox_think`**), immutable dataset tags (`vox-mens-data-vox-lang` `v2`, `vox-mens-eval-vox-lang-bench` `v1`), and `/gsd-code-review --fix` (`CR-01..05`, `WR-01..08`, `IN-02..03`) including persistent same-volume `.hf-stage` hard-link staging and `voxup` macOS `universal-apple-darwin` + `.app` symlink preservation.

### What Worked
- **Paired Item-by-Item Routing Before Retraining:** Measuring `0.8B` `dogfood_v7` vs `v6` on all `166` `heldout_bench_v2` tasks ($p = 1.000$ at `2.30×` speed) saved ~16 hours of redundant `2B`/`4B` GPU runs and concentrated compute on `9B` and `27B`.
- **Matching `<think>` Replay Depth to Model Scale:** Replacing 20–50 token 2-bullet math templates with 4-step exact-verified symbolic derivations + interpreter state tables eliminated `<think>` trace compression on `9B` (`39.1% -> 62.5%` `math500_think`) and `27B` (`99.2%` `vox_think`).

### What Was Inefficient
- Staging multi-hour `27B` Xet uploads inside macOS `/var/folders` (`std::env::temp_dir()`) hit OS `dirhelper` reaping at inline commit time (`os error 2`); moving staging to same-volume `<run_parent>/.hf-stage` with `hard_link` blobs (`FIX-CR-04`) eliminated both the reaper hazard and 54 GB staging copies.

### Patterns Established
- **Same-Volume Hard-Link Staging (`scratch_for_run` + `stage_immutable_blob`):** Never stage multi-gigabyte ML checkpoints into OS `$TMPDIR` via `fs::copy`; hard-link immutable `.safetensors` into `<run_parent>/.hf-stage` so staging is $O(1)$ and immune to tmp reapers.
- **Window-Bounded Shuffled-Bin Checkpointing (`FIX-WR-01`):** Any offline/windowed sequence packer that shuffles bins must persist `window_min_idx` on mid-window pause/OOM and advance `pair_offset` to `window_max_idx + 1` only at window completion.

---

## Cross-Milestone Trends

| Milestone | Shipped | Phases | Plans | Key Theme |
|-----------|---------|--------|-------|-----------|
| **v1.0** | 2026-09-30 | 6 | 23 | Architectural Housekeeping & Dead-Crate Disposal |
| **v1.3** | 2026-10-13 | 6 | 33 | Self-Maintaining Public Docs & Deterministic Drift Gate |
| **v1.5** | 2026-10-16 | 74 | 241 | Unified Holistic Stream (Waves 0–6: KB, Discoverability, OpenWiki, Autonomy, Atlas, Trials, Terminal, Scientia, Runtime, Clavis, Mens, Mesh, Humane UX) |
| **v1.6** | 2026-10-16 | 12 | 25 | Production Stability, Zero-Mock Surface Reality & Mens Continuous Training Flywheel |
| **v1.7** | 2026-10-19 | 9 | 18 | Centralized Postgres Telemetry, Private `vox-ops` Extraction, Ludus 3-Way SoC, Zero-Cheat Leaderboard, Codebase/History Scrub, Live Helios Deployment & 5-Spoke MENS Safetensors Evaluation |
| **v6.4** | 2026-11-08 | 5 | 5 | Full-Canvas White/Gold Carrara Marble Unification, Painted Monument Simulator & Zero-Monospace Typography |
| **v6.7** | 2026-11-10 | 7 | 19 | Monorepo Defactoring, Zero Dev Cycles, Keystone Splits, `crates.io` Tier 1–3, Sub-15s Pre-Push & Worktree Consolidation |
| **v6.8** | 2026-11-12 | 11 | 13 | Physical Multi-Repo Extraction, Keystone Firewalls, `crates.io` Wave 2/3 (`33` Crates), Roman Visual READMEs, Public Path Portability & Federated Mirror Auto-Sync |
| **v5.6** | 2026-11-13 | 11 | 22 | Reasoning Where the Lane Needs It |
| **v5.7** | 2026-11-13 | 12 | 35 | Vox ↔ Python Bridge, Tolerant CLI, Docs Parity/SSOT, Gated Qwen3 Training & MENS Crucible Studio |
| **v6.9** | 2026-11-12 | 2 | 3 | Build Velocity, Structural DAG Decoupling, Apple Silicon Linker Optimization & MENS Multi-Spoke Corpus/QLoRA Pipeline |
| **v7.1** | 2026-11-13 | 6 | 6 | Public Release Readiness, Zero-Red Gate Convergence, 4-Repo Federation Reconciliation & Release Governance (`24/24` reqs) |
| **v7.3** | Active (`425–428` done) | 4 / 6 | 4 / 6 | Nov 2026 Dense MENS QLoRA Ladder Calibration (`2B/4B/9B/27B` uncapped Metal runs) & Paired Gate Evaluation |
| **v7.4** | 2026-11-14 | 6 | 6 | Axis Live Control Wiring, Zero-Emoji Vector Semiotics, shadcn/Tailwind v4 Upgrade & Bento CV Flywheel (`24/24` reqs) |
| **v7.5** | 2026-11-15 | 7 | 29 | Roman Scriptorium Warp-Class Agentic Terminal, Stateful PTY, Chat Harness, CV Flywheel & Build Contention Elimination |
| **v7.6** | 2026-11-16 | 9 | 14 | Unified Light ↔ Deep Research Continuum, Extreme-Data Streaming, Scientia Flywheel & Concilium Swarm Observatory (`38/38` reqs) |
| **v7.7** | Active (`453–457.2` done) | 7 / 8 | 7 / 8 | HF Hub Auto-Sync, Model Cards v3, Free Inference Providers, Space Playground & `0.8B v2` Canary (`73.1% pass@1`) |
| **v7.9** | 2026-11-17 | 6 | 6 | Universal Multi-Repo KB Isolation, Polyglot Graphify PPR/Cross-Edges, Tiered OpenWiki Self-Heal & OpenWiki Studio |
| **v8.0** | 2026-11-17 | 6 | 6 | Axis Terminal SOTA (`Notify` PTY, Nushell, VoxLang REPL, Spoke 9 & `terminal-bench.v1.json`) |
| **v8.1** | 2026-11-18 | 6 | — | Research & KB Romanesque / Slate UX Overhaul, Progressive Disclosure & Concept-Art CV Flywheel |
| **v8.2** | 2026-11-18 | 6 | — | Scientia Publication Classification, 7-Stage Lifecycle & `arXiv.org` Control Studio |
| **v8.3** | 2026-11-18 | 6 | — | Unified Research, 3-Layer Federated KB & Scientia Publication Flywheel |
| **v8.4** | 2026-11-18 | 6 | — | Research UX Journey, 4 Statistical Archetypes, Live KB Preflight & Confidence Gate |
| **v8.5** | 2026-11-18 | 6 | — | Research Click-Tax Elimination, Wave Steering & Unified KB Scoping |
| **v8.6** | 2026-11-18 | 7 | — | Above-Fold Research Synthesis, Discovery Chrome Dedup & Non-Modal Doc Studio |
| **v8.7** | 2026-11-18 | 6 | — | Workspace-Wide Non-Modal Doc Dock (`vox://open-doc`) & Multi-Surface E2E Closure |
| **v8.8** | 2026-11-18 | 6 | — | `voxlang.org` Tutorials, Federated KB/OpenWiki & Axis Guide Upgrade |
| **v8.9** | 2026-11-18 | 7 | — | Adversarial `voxlang.org` Overhaul, Bespoke `.webp` Infographics, Regression Specs & Pre-Merge Review Closure |
| **v9.0** | 2026-11-19 | 3 | 3 | Frontpage GUI Tour Carousel, `-94.5%` Load-Time Optimization & CV Flywheel (`16/16` reqs) |
| **v9.6** | 2026-11-30 | 5 | 5 | `dogfood_v7` Structural AST Dedup, Multi-Step Verified `<think>`, `W-BFD` (`2.30×` speedup) & `5/5` Gated `0.8B–27B` Release (`21/21` reqs) |
