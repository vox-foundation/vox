# Milestone `v11.4` (`voxlang-roman-unification-autotour-v114`) — Stack & Live Auto-Tour Pipeline Research

**Scope:** Phase 640+ split-brain reconciliation (`v11.0` local workspace $\rightarrow$ `origin/main` single-truth convergence) and the deterministic BLAKE3-gated Playwright + Sharp live-GUI Auto-Tour + authentic Pass-1/Pass-2 CV Flywheel capture pipeline (`crates/vox-gui/ui`, `docs-astro`, `.github/workflows/docs-deploy.yml`).

---

## 1. Split-Brain Reconciliation (`v11.0` Local Workspace $\rightarrow$ `origin/main`)

### 1.1 Measured Git Topology & Root Cause of Split-Brain

Read-only inspection of `git status --short`, `git branch -vv`, `git worktree list`, `git merge-base HEAD origin/main`, `git log --oneline origin/main`, and `git diff --stat origin/main` reveals a **three-way branch divergence**:

1. **`origin/main` (`af0ec2dcd`, PR `#774`, merged 2026-12-09 05:39 UTC):**
   - Advanced `11` commits past `0c694a8b1` (`tag: v9.8`), landing `v9.10` True Hourglass CI (`c7c489784`, `#760`), `v10.0` Axis CLI ergonomics (`9a1c71065`, `#762`), `v10.3`/`v10.4` Chat Sanctuary (`542ea62d6`, `#764`), `v10.1` Axis Accounts, external-booking-app Sidebar & Telemetry (`0d2ecd4bb`, `#771`), and PR `#774` (`af0ec2dcd`).
   - **Why PR `#774` introduced split-brain:** PR `#774` committed `docs-astro/src/components/VoxCvBeforeAfterLoupe.astro`, `docs-astro/src/data/{tour-manifest,cv-before-after}.v1.json`, `.github/workflows/docs-deploy.yml` GUI path triggers, and `docs-astro/src/data/carousels.ts` advertising `7` `.vox` VUV v2 self-hosted views (`vox ci gui-vuv-sync --check`), `vox build --target=svelte-ts --backend=rust-tauri`, `35` VUV v2 rules, and Stage-1 `cv_digest.rs` JSON repair digests. Because **none** of the `v11.0` Rust crates, CLI subcommands, `.vox` GUI sources, or SSOT architecture docs existed on `origin/main`, PR `#774` commit 3 (`fix(docs): point carousel links to main-existing how-to guides on PR #774`) had to rewrite `carousels.ts` links away from `/architecture/vuv-v2-compile-time-gui-guarantees-ssot-2026/` and `/architecture/chat-auto-cv-flywheel-routing-ssot-2026/` to `/how-to/how-to-author-views/` and `/how-to/how-to-axis-workbench/`.
2. **Primary Worktree (`$HOME/dev/vox`, branch `wip/v104-aurora-and-mens-v103` at `2e9102b42`):**
   - Rooted at merge-base `0c694a8b1` (`v9.8`), **11 commits behind `origin/main`** and **15 local commits ahead** (`13390db02..2e9102b42`), plus **346 modified tracked files and 124 untracked files/directories** (`1,245` files changed, `+55,508` / `-33,176` vs. `origin/main`).
   - **Critical Merge Hazard:** Merging or rebasing `wip/v104-aurora-and-mens-v103` directly onto `origin/main` will resurrect files deleted in `v9.10` (`#760`, including `scripts/ci/test-health.mjs`, `scripts/ci/test-scope-hook.mjs`, `.agents/hooks.json`, `.claude/settings.json`, `.cursor/hooks.json`, and `.planning/workstreams/ci-hourglass/**`) and collide with squash-merged commits from `#762`, `#764`, `#771`, and `#774`.
3. **Sibling Ship Worktree (`/private/tmp/vox-ship-v113`, branch `origin/feat/v11.3-orchestrator-telemetry-self-improvement` at `043a59177`):**
   - Already cleanly branched off `origin/main` (`8` commits ahead, `164` files changed, `+17,525` / `-3,002`) with `ci.yml` `ssot-autoregen` commits (`d6bc7b7b8`, `f5bdbc31c`, `c4eee46ce`) applied. It isolates the `v11.1` + `v11.3` Orchestrator `decide()` unification, Gemini Dec 2026 discovery, `vox-llm-egress::thinking_budget`, `capability_override.rs`, `tombstone.rs`, `autonomic_worker.rs`, `socrates_verdict.rs`, and OTLP telemetry loop.

### 1.2 Inventory of Local Unlanded Strata vs. `origin/main`

| Stratum | Local Paths / Symbols Missing from `origin/main` | Target Landing Vehicle |
|---|---|---|
| **A. Orchestrator & Telemetry (`v11.1` + `v11.3`)** | `crates/vox-llm-egress/src/thinking_budget.rs`, `crates/vox-orchestrator/src/{socrates_verdict.rs, orch_daemon/autonomic_worker.rs, models/{capability_override,select_tests,tombstone}.rs}`, `crates/vox-telemetry-otlp/src/{otlp_json,project,redact,upload}.rs`, `crates/vox-config/src/{inference,resolve_egress}.rs`, `contracts/reports/{v111-orchestrator-telemetry-learning-proof,v113-orchestrator-self-improvement-proof}.v1.json` | **Wave 0:** Existing branch `origin/feat/v11.3-orchestrator-telemetry-self-improvement` (`043a59177`) |
| **B. New Workspace Crate (`v11.0` Svelte 5 + Tauri 2)** | `crates/vox-codegen-svelte/**` (Svelte 5 runes `$state`/`$derived`/`$props`, `{#snippet}`, `.svelte.ts` stores, SvelteKit `adapter-static` `ssr = false`), `Cargo.toml` workspace member, `docs/src/architecture/{layers.toml,where-things-live.md}`, `docs/src/api/vox-codegen-svelte.generated.md` | **Wave 1 (`Phase 640` Core `v11.0` PR)** |
| **C. Compiler, VUV v2 Engine & Importers (`v11.0`)** | `crates/vox-ast/src/decl/{fundecl,ui}.rs`, `crates/vox-compiler/src/**` (`extern component`, `Target::SvelteTs`, `app_contract.rs`, `contract_ir/{mod,project}.rs`, `lowering_shared/{jsx,primitive_tags}.rs`, `tokens/mod.rs`, `typeck/{builtins,effect_check,registration}.rs`), `crates/vox-codegen/src/{cv_digest,gui_vuv_sync,type_importer,ui_lifter,frontend_backend,emission_profile,syntax_k}.rs`, `crates/vox-codegen/src/web_ir/{validate,validate_layer,validate_layout,validate_overlay,validate_palette,validate_totality,validate_typography,emit_tsx,lower}.rs`, `crates/vox-codegen-ts/src/{tauri_commands_emit,emitter,vox_client}.rs`, `crates/vox-tauri-codegen/src/lib.rs`, `crates/vox-rn-codegen/**` (`tests/vuv2_parity_test.rs`), `examples/golden/svelte_tauri_workbench/**`, `26` `examples/forbidden/vuv2_*.vox` fixtures | **Wave 1 (`Phase 640` Core `v11.0` PR)** |
| **D. CLI Commands & CI Guards (`v11.0`)** | `crates/vox-cli/src/commands/import_ui.rs` (`vox import-ui`, `vox import-types`), `crates/vox-cli/src/commands/{build,check,compile}.rs` (`--target=svelte-ts --backend=rust-tauri`), `crates/vox-cli-ci/src/cmd_enums.rs` & `crates/vox-cli/src/commands/ci/{pre_push,run_body}.rs` (`vox ci gui-vuv-sync`, `vox ci spoke-policy-guard`, `vox ci syntax-k-v11-check`), `crates/vox-cli/tests/fixtures/command_catalog_paths_baseline.txt` | **Wave 1 (`Phase 640` Core `v11.0` PR)** |
| **E. MENS oMLX & Spoke Scope Firewall (`v11.0`)** | `crates/vox-plugin-mens-candle-core/src/mlx_export.rs` (`vox mens export-mlx`), `crates/vox-populi/src/mens/tensor/spoke_policy_guard.rs`, `crates/vox-corpus/src/corpus/{v11_heldout_suites,v11_spoke_corpora}.rs`, `contracts/mens/spoke-scope-policy.v1.{yaml,schema.json}`, `contracts/eval/{heldout-digests.v1,syntax-k-v11-baseline}.json`, `mens/config/mix-ui-interop.yaml` | **Wave 1 (`Phase 640` Core `v11.0` PR)** |
| **F. Vox Axis `v10.4` Aurora + `v10.5` Living Rome + `v11.0` `.vox` Self-Hosting & In-Chat CV** | `crates/vox-gui/vox_src/{ApprovalsView,CommandCatalogForm,GsdStudioView,HarnessHealthView,ModelsView,PoliciesView,SkillsPluginsView}.vox`, `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx`, `contracts/frontend/surface-ownership.v1.yaml` (`authoring_track: vox-vuv-hybrid`), `crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs`, `ChatCvFlywheelReceipt.{tsx,test.tsx}`, `ChatTurnEventRow.tsx`, `contracts/gui/{turn-event-kinds.v1.json,axis-drive.v1.yaml,drive-console.v1.yaml,component-registry.v1.json,surface-registry.v1.yaml}`, `urbsSceneRig.v1.ts`, `castellumSceneRig.v1.ts`, `periodicLoopClock.ts`, `DiegeticFxStage.tsx`, `PhotorealisticCanvasFx.ts`, `LudusSandbox.tsx`, `HarnessRiverPanel.tsx`, `riverCanvasRenderer.ts`, `public/assets/romanesque/*`, `e2e/review/{temporalCvMetrics.ts,v105-living-rome-temporal-flywheel.spec.ts,v110-vox-axis-vuv-flywheel.spec.ts}` | **Wave 1 (`Phase 640` Core `v11.0` PR)** |
| **G. Architecture SSOT Docs & Carousel Link Restoration** | `docs/src/architecture/{vuv-v2-compile-time-gui-guarantees-ssot-2026,chat-auto-cv-flywheel-routing-ssot-2026,svelte5-tauri2-fullstack-codegen-research-2026,vox-axis-self-hosting-dogfood-roadmap-2026,mens-spoke-training-boundary-ssot-2026,vox-token-efficiency-and-syntax-k-research-2026,living-polychrome-rome-temporal-cv-2026,voxlang-dynamic-gui-autotour-cv-pipeline-2026}.md`, plus restoring the canonical SSOT `linkHref` targets in `docs-astro/src/data/carousels.ts` (`lines 190, 210, 244`) and updating `docs/src/{how-to/how-to-author-views.md,how-to/how-to-axis-workbench.md,reference/vox-web-stack.md,tutorials/tut-ui-integration.md}` | **Wave 1 (`Phase 640` Core `v11.0` PR)** |
| **H. MENS `v9.9`/`v10.3`/`v11.2`/`v11.3` Rust RFT & ORPO Training Artifacts** | `crates/vox-corpus/src/corpus/rust_v98_exec/{bank_v99,bank_v113}/**`, `crates/vox-ml-cli/src/commands/corpus/{distill_rust_rft,rust_spoke_mix}.rs`, `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/orpo.rs`, `patches/{peft-rs-1.0.3,qlora-rs-1.0.5}/**`, `mens/config/eval-gates-{harness-v99,rust-v99,rust-v103}-*.yaml`, `contracts/reports/mens-rust-*` | **Wave 2 (Separate MENS Training PR — keep decoupled from `v11.0`/`v11.4` GUI + site overhaul)** |

### 1.3 Phase 640 Zero-Revert Landing & Verification Sequence

Do **not** branch from `wip/v104-aurora-and-mens-v103`. Execute the following deterministic sequence in an isolated worktree branched directly off `origin/main` (after merging `feat/v11.3-orchestrator-telemetry-self-improvement`):

1. **Merge Wave 0 (`origin/feat/v11.3-orchestrator-telemetry-self-improvement`, `043a59177`) to `main` first:**
   - Eliminates overlapping hunks in `vox-orchestrator`, `vox-llm-egress`, `vox-config`, `vox-secrets`, and `contracts/secrets/*`.
2. **Cut a clean worktree from updated `origin/main` (`feat/v11.0-vuv-svelte-tauri-unification`):**
   - Transplant **only** Strata B–G onto the clean `origin/main` base. Verify `git status -- scripts/ci/test-health.mjs .agents/hooks.json .planning/workstreams/ci-hourglass` stays empty so zero `v9.10` deletions are resurrected.
   - Apply targeted single-row sorted insertions into `contracts/index.yaml`, `contracts/cli/command-registry.yaml`, `contracts/operations/catalog.v1.yaml`, and `contracts/ci/crate-edges.allow.v1.json` (never re-serialize full YAML/JSON files — verify `git diff --numstat -- contracts/`).
3. **Satisfy `vox-arch-check` 3-Way Parity (`layers.toml:71-73`):**
   - Verify `vox-codegen-svelte` appears in `Cargo.toml` `[workspace.members]`, `docs/src/architecture/layers.toml` (with `layer`, `description`, `max_loc`), and `docs/src/architecture/where-things-live.md`, then run `cargo run -p vox-arch-check`.
4. **Run All Deterministic SSOT Generators in Dependency Order (`ssot_drift.rs:202-495`):**
   - `cargo run -p vox-cli -- ci gui-vuv-sync --write` (compiles all `7` `crates/vox-gui/vox_src/*.vox` into `crates/vox-gui/ui/src/generated/vuv/*.tsx` and verifies non-comment value imports + JSX wiring in host TSX views via `gui_vuv_sync.rs:305-320`).
   - `pnpm --dir crates/vox-gui/ui run tokens:build` (regenerates `tokens*.generated.{css,ts}` from `tokens/semantic*.json`).
   - `cargo run -p vox-cli -- ci operations-sync --target all --write`
   - `cargo run -p vox-cli -- ci command-sync --write`
   - `cargo run -p vox-cli -- ci gui-surface-registry --write`
   - `cargo run -p vox-cli -- ci gui-surface-coverage --write`
   - `cargo run -p vox-cli -- ci capability-sync --write`
   - `cargo run -p vox-cli -- ci capability-index --write`
   - `cargo run -p vox-cli -- ci crate-api-sync --write` (emits `docs/src/api/vox-codegen-svelte.generated.md`; satisfies `check_docs_ssot` zombie-stub check in `docs.rs:72-105` and `crate_api_docs` in `ssot_drift.rs:366`).
   - `cargo run -p vox-cli -- ci wiki-sync --write`
   - `cargo run -p vox-cli -- ci affected-crates --regen --out contracts/ci/crate-graph.v1.json`
   - `cargo run -p vox-cli -- ci doc-inventory generate` (`docs/agents/doc-inventory.json` tracks Rust line counts and fails `--complete` after any `.rs` edit).
5. **Prove Non-Healing CI `ssot-drift` & `drift_gate` Parity Locally (`0` Reverts Guaranteed):**
   - Run `env CI=1 cargo run -p vox-cli -- ci ssot-drift` (`CI=1` disables `auto_heal` in `docs.rs:459`, running all 36 `ssot_drift_stages()` in strict read-only CI mode).
   - Run `cargo run -p vox-doc-pipeline -- --lint-only` (verifies YAML frontmatter, `topic`/`domain` taxonomy prefLabels, `40–120`-word `<!-- kb:summary -->` blocks, and zero growth in `contracts/documentation/kb-facet-backlog.v1.yaml`).
   - Run `cargo run -p vox-cli -- ci doctest-md --strict` (compiles every fenced `vox` block across new/updated docs).
   - Run `cargo run -p vox-cli -- audit docs --check-drift` (`evaluate_drift_gate` + `evaluate_corpus_ratchet` in `crates/vox-doc-pipeline/src/claims/gate.rs:206-230` — passes with zero suppressions because every `v11.0` CLI command, crate, and `.vox` path cited in `README.md`, `index.mdx`, `carousels.ts`, tutorials, and how-to guides now exists in tree).
   - Run `cargo run -p vox-cli -- ci check-links` and `pnpm --dir crates/vox-gui/ui run build` + `pnpm --dir docs-astro build`.

---

## 2. Genuine Live-GUI Auto-Tour & Authentic Pass-1/Pass-2 CV Capture Pipeline

### 2.1 Forensic Audit of Current `crates/vox-gui/ui` & `docs/src/assets/axis/hd/`

Inspection of `crates/vox-gui/ui/package.json`, `playwright.config.ts`, `e2e/review/frontpage-tour-capture.spec.ts`, `e2e/lib/tauriMockRich.ts`, and `docs/src/assets/axis/hd/` (`64` `.webp` files across `16` slugs) exposes **five concrete defects** that Phase 641+ must close:

1. **48 of 64 HD WebP files (`12` slugs, including `9/10` frontpage `tour_slides`) are stale from `Nov 19 07:22–07:23`:**
   - `urbs-civilization`, `urbs-imperium-inspector`, `chat-multidock`, `harness`, `research`, `memory`, `doc-reader`, `publications`, `theme`, plus tutorial slides `vox-search`, `discovery`, `scientia` were last captured during Milestone `v9.0` (`Phase 533`).
   - Visually verified in `urbs-civilization-light-1280.webp`: shows the retired pre-`v10.1` sidebar header (`<< >> x` buttons and uppercase `TESTER@VOX · V0.6.0+LOCAL (DEV)`) instead of the `v10.1` external-booking-app drag-snap sidebar (`<` collapse chevron + `tester@vox LOCAL` pill seen in Dec 8 `gsd-light-1280.webp`), lacks `v10.5` Living Polychrome Rome (`urbsSceneRig.v1.ts` / `castellumSceneRig.v1.ts`), and `chat-multidock` lacks `<ChatCvFlywheelReceipt>`.
2. **`cv-flywheel-before-*` and `cv-flywheel-after-*` (`8` files, Dec 8 `18:43`) are 100% synthetic HTML mockups:**
   - Visually verified in `cv-flywheel-before-light-1280.webp`: rendered from a fake standalone HTML page (`VOX AXIS Develop > Audit & Gate Health`, fake green `.vox` text labels in a flat sidebar, red dashed `BUG 1 / BUG 2 / BUG 3` callout boxes, and a fake black footer) — **not** the real `HarnessHealthView.tsx` + `HarnessHealthVuvDeck.tsx` (`WORKSPACE > HARNESS HEALTH`) captured two hours earlier in `harness-health-light-1280.webp` (`Dec 8 16:13`).
3. **`chat_get_messages` in `frontpage-tour-capture.spec.ts:405-409` emits invalid `TurnEventDto` kinds:**
   - `installTourMockOverrides()` supplies `kind: 'thinking' | 'tool_start' | 'tool_end'`. `TURN_EVENT_KINDS` in `crates/vox-gui/ui/src/lib/turnEvents.ts:7-17` only admits `['skill_activated', 'delegation_spawned', 'research_milestone', 'tool_receipt', 'receipt_claims', 'routing_decision', 'research_trace', 'cv_flywheel_pass', 'cv_flywheel_verdict']`. Because `isKnownTurnEvent()` (`ChatTurnEventRow.tsx:37`) returns `false`, **zero** turn-event chips or `<ChatCvFlywheelReceipt>` loupes render in `chat-multidock`!
4. **Missing surfaces & asymmetric raw PNG naming in `frontpage-tour-capture.spec.ts`:**
   - `mens` (`#view=mens`, `MensTrainingView.tsx`), `models` (`#view=models`, `.vox`-self-hosted `ModelsView.vox` $\rightarrow$ `ModelsVuvDeck`), and `harness-health` (`#view=harness-health`, `.vox`-self-hosted `HarnessHealthView.vox` $\rightarrow$ `HarnessHealthVuvDeck`) are not captured in `frontpage-tour-capture.spec.ts`.
   - Captures 1–4 emit `<slug>.png` + `<slug>-slate.png` while captures 5–14 emit `<slug>-arcane.png` + `<slug>-slate.png`, requiring manual filename surgery.
5. **Async dark-plate canvas race on theme switch (`LudusSandbox.tsx:314`, `HarnessRiverPanel.tsx:244`):**
   - Switching `data-theme` from `'arcane'` to `'slate'`/`'void'` swaps canvas background `Image` URLs (`-carrara.webp` $\rightarrow$ `-slate.webp`) asynchronously. `captureDarkVariant()`'s `page.waitForTimeout(250)` (`frontpage-tour-capture.spec.ts:600`) races image decode + canvas repaint on CI runners.

### 2.2 End-to-End Capture, Sharp WebP & BLAKE3 Manifest Pipeline Architecture

```mermaid
flowchart LR
  SRC["crates/vox-gui/{vox_src,ui/src}/**\ncontracts/gui/**"] --> HASH["vox ci gui-tour-parity\n(vox_crypto::secure_hash BLAKE3)"]
  HASH -->|drift or --force| PW["Playwright Chromium Headless\n1440x900 @ DSF=2 (2880x1800 PNG)\n--disable-partial-raster"]
  PW --> SHARP["docs-astro/scripts/encode-axis-tour.mjs\n(Sharp 0.35.4: 1280w + 2560w + animated WebP)"]
  SHARP --> ASSETS["docs/src/assets/axis/hd/*.webp\ndocs/src/assets/axis/axis_hero_tour.webp\ncrates/vox-gui/assets/tours/axis_hero_tour.webp"]
  SHARP --> DATA["docs-astro/src/data/tour-manifest.v1.json\ndocs-astro/src/data/cv-before-after.v1.json"]
  ASSETS --> ASTRO["pnpm --dir docs-astro build\n(setup-content.mjs -> public/assets/axis/)"]
  DATA --> ASTRO
```

#### Exact Orchestration Commands (VoxLang-First Glue + Zero New Dependencies)

1. **BLAKE3 Source Tree Fingerprint & Gate (`vox-cli-ci` via `vox_crypto::secure_hash`):**
   - Per `AGENTS.md §Cryptography Policy`, never use raw `sha2` or Node `crypto.createHash('sha256')` on Vox provenance manifests. `crates/vox-cli-ci` already depends on `vox-crypto` (`crates/vox-cli-ci/Cargo.toml:61`).
   - Add `vox ci gui-tour-parity [--write-fingerprint]` in `crates/vox-cli-ci/src/gui_tour_parity.rs` computing a canonical BLAKE3 Merkle digest (`vox_crypto::hex_encode(&vox_crypto::secure_hash(...))`) over sorted `(repo_rel_path, byte_len, file_blake3)` entries across:
     - `crates/vox-gui/vox_src/**`
     - `crates/vox-gui/ui/src/**`
     - `crates/vox-gui/ui/public/assets/romanesque/**`
     - `crates/vox-gui/ui/tokens/**`
     - `contracts/gui/**`
     - `contracts/frontend/surface-ownership.v1.yaml`
   - Store `"gui_source_blake3"` in `docs-astro/src/data/tour-manifest.v1.json` (retain `"gui_source_sha256"` as an alias equal to or alongside `"gui_source_blake3"` during transition, and update `VoxCvBeforeAfterLoupe.astro:6` to read `(tourManifest.gui_source_blake3 ?? tourManifest.gui_source_sha256).slice(0, 12)`).

2. **Playwright Live-GUI Capture (`crates/vox-gui/ui/e2e/review/frontpage-tour-capture.spec.ts`):**
   - Configure `test.use({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, launchOptions: { args: ['--disable-partial-raster', '--force-color-profile=srgb'] } })` so every master PNG is `2880×1800` (`16:10`) with zero Chromium 256px partial-raster tile artifacts.
   - Standardize output filenames in `OUT_DIR` (`crates/vox-gui/ui/test-results/tour-captures`) to `<slug>-light.png` (`data-theme="arcane"`) and `<slug>-dark.png` (`data-theme="slate"` — `themeContract.ts:172` maps `[data-theme="slate"], [data-theme="void"]` identically; using `'slate'` aligns with `v110-vox-axis-vuv-flywheel.spec.ts:60`).
   - Replace fixed `waitForTimeout(250)` in `captureDarkVariant` with a deterministic settle barrier:
     1. Set `document.documentElement.setAttribute('data-theme', theme)` and `localStorage.setItem('vox-theme', theme)`.
     2. Blur `document.activeElement` and `page.mouse.move(0, 0)`.
     3. Wait inside `page.evaluate` for `document.fonts.ready`, every visible `<img>` (`complete && naturalWidth > 0`), and `3` consecutive `requestAnimationFrame` ticks so `LudusSandbox` and `HarnessRiverPanel` canvas plates finish decoding and painting their `-slate.webp` / `-carrara.webp` backdrops.
   - Capture the complete **16-surface live matrix** (`32` `2880×1800` master PNGs + `4` Pass-1/Pass-2 CV repair PNGs = `36` master frames, all gated on `axeViolations === 0` & `outerOverflowPx === 0` except the intentionally seeded Pass-1 defect frame):
     1. `urbs-civilization` (`#view=gamify`, `ludus-subtab-urbs` — Living Polychrome Rome `urbsSceneRig.v1.ts` + `v10.1` external-booking-app sidebar)
     2. `urbs-imperium-inspector` (click `[data-urbs-landmark="FORVM"]` — Blast Radius upstream/downstream inspector)
     3. `chat-multidock` (`#view=chat`, `chat-header-preset-multi` — updated `chat_get_messages` with valid `TURN_EVENT_KINDS`: `routing_decision`, `tool_receipt`, and `cv_flywheel_verdict` with base64 `data:image/webp;base64,...` thumbnails so `<ChatCvFlywheelReceipt>` renders live inside the transcript alongside the Execution rail)
     4. `harness` (`#view=harness` — `AQVAEDUCTUS` 4-sluice verification river + `castellumSceneRig.v1.ts`)
     5. `research` (`#view=research` — Socrates NLI claim cards + `HippoRAG + Tantivy` session)
     6. `memory` (`#view=memory` — 3-shard Federated KB hybrid RRF recall)
     7. `doc-reader` (`vox://open-doc` non-modal Doc Studio beside live `Memory`)
     8. `publications` (`#view=publications` — 7-stage `arXiv` Scientia pipeline)
     9. `theme` (`#view=settings` $\rightarrow$ `Theme` — 4 enforced WCAG profiles)
     10. `mens` (`#view=mens` — `MensTrainingView.tsx` QLoRA/W-BFD/oMLX Crucible Studio)
     11. `models` (`#view=models` — `.vox`-self-hosted `ModelsView.vox` $\rightarrow$ `ModelsVuvDeck` + 4-speed clutch routing matrix)
     12. `gsd` (`#view=gsd` — `.vox`-self-hosted `GsdStudioView.vox` $\rightarrow$ `GsdStudioVuvDeck`)
     13. `harness-health` (`#view=harness-health` — `.vox`-self-hosted `HarnessHealthView.vox` $\rightarrow$ `HarnessHealthVuvDeck`, doubles as Pass-2 clean frame!)
     14. Tutorial knowledge captures: `vox-search` (`#view=vox-search`), `discovery` (`#view=activity`), `scientia` (`#view=scientia`).

3. **Sharp `1280w`/`2560w` + Animated `axis_hero_tour.webp` Encoder (`docs-astro/scripts/encode-axis-tour.mjs` invoked by `vox run scripts/docs/refresh-axis-tour.vox`):**
   - `docs-astro/package.json:23` already ships `"sharp": "^0.35.4"` (`libvips` with native animated WebP `pageHeight` + `delay` support verified in `docs-astro/node_modules/sharp/lib/index.d.ts:1263-1267,1746`). No `ffmpeg`, `cwebp`, or new npm dependency is required.
   - For every `<slug>-{light,dark}.png` (`2880×1800`):
     - Emit `docs/src/assets/axis/hd/<slug>-{light,dark}-2560.webp` via `sharp(png).resize(2560, 1600, { kernel: 'lanczos3' }).webp({ quality: 82, effort: 6, smartSubsample: true })`.
     - Emit `docs/src/assets/axis/hd/<slug>-{light,dark}-1280.webp` via `sharp(png).resize(1280, 800, { kernel: 'lanczos3' }).webp({ quality: 80, effort: 6, smartSubsample: true })`.
   - For the 5-stop animated `axis_hero_tour.webp` (`urbs-civilization`, `chat-multidock`, `harness`, `research`, `gsd` — `6,800 ms`/stop within the `6.5s–7.5s` contract and `<= 450 KiB` payload budget):
     - Resize each stop's Light frame to `1280×800` RGBA raw buffer, concatenate the 5 RGBA buffers vertically (`1280 × 4000`), and encode via `sharp(joinedRgba, { raw: { width: 1280, height: 4000, channels: 4, pageHeight: 800 } }).webp({ quality: 70, effort: 6, loop: 0, delay: [6800, 6800, 6800, 6800, 6800] })` to both `docs/src/assets/axis/axis_hero_tour.webp` and `crates/vox-gui/assets/tours/axis_hero_tour.webp`.
   - Wrap the full pipeline in committed `.vox` automation `scripts/docs/refresh-axis-tour.vox` (`vox run scripts/docs/refresh-axis-tour.vox`):
     1. Runs `pnpm --dir crates/vox-gui/ui run tokens:build`.
     2. Executes `env VOX_TOUR_CAPTURE=1 VOX_TOUR_DSF=2 pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/frontpage-tour-capture.spec.ts --project=chromium`.
     3. Executes `node docs-astro/scripts/encode-axis-tour.mjs` to encode all `1280w`/`2560w` WebPs, `axis_hero_tour.webp`, `docs-astro/src/data/tour-manifest.v1.json`, and `docs-astro/src/data/cv-before-after.v1.json`.
     4. Calls `vox ci gui-tour-parity` to stamp and verify the BLAKE3 manifest digest.

### 2.3 Authentic Pass-1 vs. Pass-2 CV Repair Pair Inside Live `crates/vox-gui/ui`

To replace the fake synthetic HTML mockups (`cv-flywheel-before-*` / `cv-flywheel-after-*`) with a **100% authentic, pixel-registered live Vox Axis repair pair**:

1. **Mount Real `#view=harness-health` Once in `frontpage-tour-capture.spec.ts`:**
   - Navigate the live `crates/vox-gui/ui` app to `/#view=harness-health` (`1440×900`, `DSF=2` $\rightarrow$ `2880×1800`) with deterministic `harness_eval_history` (`3` runs) and `harness_eval_regressions` (`1` regression) in `installTourMockOverrides()`.
   - Because Pass 1 and Pass 2 are captured on the **exact same mounted React + Tauri-mocked Axis shell** (with `--disable-partial-raster`, mouse parked at `(0, 0)`, and focus blurred), the `AXIS STUDIO` external-booking-app sidebar, `WORKSPACE > HARNESS HEALTH` top pill bar, and bottom engine status bar align to the exact pixel when `<VoxCvBeforeAfterLoupe />` scrubs `clip-path: inset(0 calc(100% - var(--wipe-pct)) 0 0)`.
2. **Seed Authentic Pass-1 Layout/Overflow/Contrast Defects (`cv-flywheel-before-{light,dark}`):**
   - Inject `<style id="vox-cv-pass1-seed">` scoped strictly to `[aria-label="Harness Health and Static Audit Gatehouse"]` reproducing three real pre-VUV-v2 defects caught by Stage 1:
     - **Toolbar wrap + horizontal clip + sub-floor tap target:** Force `[aria-label="Spoke category filters"]` to `flex-wrap: nowrap; min-width: 980px` with `button.vox-brass-plaque-btn { height: 24px !important; padding: 0 22px !important; }` inside an `overflow: hidden` container $\rightarrow$ triggers real `clippedInteractiveCount >= 1` and sub-`38px` desktop tap-target failure in `auditDomQualityInPage('harness-health')` (`audits.ts`).
     - **WCAG AA contrast leak (`~2.1:1`):** Override `table td, .text-text-secondary, .text-text-muted` inside the gatehouse section to `#b5aea0` under `arcane` (`#f6f1e7` surface) and `#505664` under `slate` (`#22262f` surface) $\rightarrow$ triggers real serious `color-contrast` violations in `AxeBuilder({ page }).analyze()` (`axeViolations >= 3`) and `lightThemeContrastLeakCount > 0`.
     - **Unframed lower whitespace waste (`> 0.38`):** Hide `[data-testid="harness-run-inspector"]`'s parent detail column and cap the run table scroll region to `max-height: 148px; flex: 0 0 auto; border: none; background: transparent` $\rightarrow$ triggers real `whitespaceWasteRatio > 0.38` and degraded `vlmOverallScore` (`~0.79–0.83`) in `evaluateVlmSurfaceCritique` / `evaluateGuiSurfaceRubric`.
   - Run the **real** Stage-1 audit functions (`auditDomQualityInPage`, `auditOverflowInPage`, `AxeBuilder`, `decodePngRgbaInPage`) on Pass 1, convert the live findings into `CvStage1FailureInput`, and serialize `stage1_digest` using the exact `cv_digest.rs` algorithm (`count_compact_tokens(raw) <= 250`, `TOK-04`). Capture `cv-flywheel-before-light.png` (`arcane`) and `cv-flywheel-before-dark.png` (`slate`).
3. **Apply Pass-2 VUV v2 / Token Repair & Re-Audit (`cv-flywheel-after-{light,dark}`):**
   - Remove `#vox-cv-pass1-seed` in-page (`document.getElementById('vox-cv-pass1-seed')?.remove()`), restoring the genuine VUV-v2-compiled `HarnessHealthVuvDeck`, `BentoCard` recessed tablets, `58/42` `MasterDetailWorkbench` split, `32px`/`36px` brass plaque controls, and semantic WCAG AA tokens.
   - Settle `3` `rAF` frames, re-run the identical `auditDomQualityInPage` + `AxeBuilder` + `decodePngRgbaInPage` + `evaluateGuiSurfaceRubric`, assert `axeViolations === 0`, `clippedInteractiveCount === 0`, `outerOverflowPx === 0`, and `afterScore >= 0.945`, capture `cv-flywheel-after-light.png` and `cv-flywheel-after-dark.png`, and write all **measured** Pass-1/Pass-2 metrics and `stage1_digest` directly to `docs-astro/src/data/cv-before-after.v1.json`.

### 2.4 Auto-Regeneration & BLAKE3 Drift Enforcement in `.github/workflows/docs-deploy.yml`

Currently, `.github/workflows/docs-deploy.yml:119-137` only checks `fs.existsSync(...)` and `!m.gui_source_sha256` without ever recomputing the hash of `crates/vox-gui/**` or running Playwright when GUI files change! Upgrade `docs-deploy.yml` (and mirror a fast read-only parity check in `docs-quality.yml` / `ssot-drift`) as follows:

1. **Expand `on.push.paths` in `.github/workflows/docs-deploy.yml` (`lines 11-15`):**
   - Add `'crates/vox-gui/ui/public/assets/romanesque/**'`, `'crates/vox-gui/ui/tokens/**'`, and `'contracts/frontend/surface-ownership.v1.yaml'` alongside `'crates/vox-gui/ui/src/**'`, `'crates/vox-gui/vox_src/**'`, and `'contracts/gui/**'`.
2. **Detect BLAKE3 Drift & Auto-Regenerate Stale Captures Before `Build Starlight` (`docs-deploy.yml` between lines 118 and 138):**
   - Build `vox-cli` alongside `vox-doc-pipeline` (`cargo build -p vox-doc-pipeline -p vox-cli --profile ci`).
   - Run `./target/ci/vox ci gui-tour-parity --check`:
     - Recomputes the canonical `vox_crypto::secure_hash` BLAKE3 digest over `crates/vox-gui/{vox_src,ui/src,ui/tokens,ui/public/assets/romanesque}/**` + `contracts/{gui/**,frontend/surface-ownership.v1.yaml}` and compares it against `docs-astro/src/data/tour-manifest.v1.json` (`gui_source_blake3`), while verifying every `1280w`/`2560w` Light & Dark `.webp`, `axis_hero_tour.webp` (`<= 480 KiB`), `stage1_digest_tokens <= 250`, `axe_violations == 0` on Pass 2, and non-Nov-19 capture freshness.
   - **If `gui-tour-parity --check` reports BLAKE3 drift on `docs-deploy.yml` (`push` to `main` or `workflow_dispatch`):**
     1. `pnpm --dir crates/vox-gui/ui install --frozen-lockfile`
     2. `pnpm --dir crates/vox-gui/ui exec playwright install chromium --with-deps`
     3. `./target/ci/vox run --mode interp scripts/docs/refresh-axis-tour.vox` (builds tokens, boots Vite via `playwright.config.ts`, captures all `2880×1800` Light/Dark tour slides + authentic Pass-1/Pass-2 `harness-health` repair pair, encodes Sharp `1280w`/`2560w` + animated `axis_hero_tour.webp` into `docs/src/assets/axis/`, and writes fresh `tour-manifest.v1.json` + `cv-before-after.v1.json`).
     4. Re-run `./target/ci/vox ci gui-tour-parity --check` (hard-fail if any slide fails `axeViolations === 0`, `outerOverflowPx === 0`, or file size/dimension budgets).
   - Run `pnpm --dir docs-astro build` (`prebuild` executes `docs-astro/scripts/setup-content.mjs:219-224`, which copies the freshly generated `docs/src/assets/axis/**` into `docs-astro/public/assets/axis/**` before `astro build` bundles `dist/`).
3. **PR-Time Parity Enforcement + Live Post-Deploy Smoke Check:**
   - In PR CI (`vox ci pre-push` / `ssot-drift` when `crates/vox-gui/**` or `contracts/gui/**` changes), `vox ci gui-tour-parity --check` warns or blocks stale `tour-manifest.v1.json` pins (and developers refresh in one command via `vox run scripts/docs/refresh-axis-tour.vox`), while `docs-deploy.yml` guarantees `https://voxlang.org` self-heals on `main` even if a GUI hotfix lands without regenerated WebPs.
   - Extend `docs-astro/tests/smoke.spec.ts` (executed by `docs-deploy.yml:259` against `BASE_URL=https://voxlang.org`) with a dedicated test asserting:
     - `[data-testid="cv-flywheel-before-after-loupe"]` and `<VoxGuiTourCarousel />` render on `https://voxlang.org/`,
     - Every tour slide and `data-loupe-before` / `data-loupe-after` WebP resolves HTTP `200` with `naturalWidth >= 1280`, and
     - The rendered `Live GUI Source Pin` short hash matches `tour-manifest.v1.json`'s `gui_source_blake3.slice(0, 12)` with `0` console/page errors.
