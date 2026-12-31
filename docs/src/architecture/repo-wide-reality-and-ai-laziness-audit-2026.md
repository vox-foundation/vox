---
title: "Repository-Wide Reality & AI-Laziness Forensic Audit (2026)"
description: "Line-level forensic audit of all 8 Vox repository domains exposing blind CI gates, paper stubs, mock fallbacks, and unverified seams alongside the DDD-reconciled Milestone v13.0 closure roadmap."
category: "Architecture SSOTs"
status: "research"
topic: "code-audit"
domain: "platform"
authorship: "llm-generated"
authorship_model: "Gemini"
training_eligible: false
---

# Repository-Wide Reality & AI-Laziness Forensic Audit (2026)

<!-- kb:summary -->
This research audit records the 2026-12-29 full-repository forensic inspection across all 138 Vox crate directories, the Vox Axis desktop and remote GUI, standalone apps and clients, the documentation site and pipeline, contracts, CI workflows, and automation scripts. It identifies why paper code and mock fallbacks passed CI, documents concrete defects with exact file and line citations across compiler, runtime, orchestrator, MENS, database, Scientia, gamification, CLI, terminal, installer, and docs surfaces, and captures the two-cycle Doubt-Driven Development reconciled ten-stage Milestone v13.0 plan designed to build out, verify, and ratchet every surface to zero unverified stubs.
<!-- /kb:summary -->

## Remediation Spine (`v13.0`)

```vox-diagram
graph {
    node ScanGate: "735: Scanners & Shrink-Only Ratchet"
    node SecCrypto: "736: Security, Vaults & vox-crypto"
    node Compiler: "737: Compiler, Codegen & Runtime"
    node OrchMcp: "738: Orchestrator, LLM Funnel & jj"
    node MensPlug: "739: MENS ML, Eval, STT & Plugins"
    node DataSci: "740: VoxDb, Embeddings & Scientia"
    node AxisGui: "741: Axis GUI, VUV & Real E2E"
    node TermCli: "742: Terminal, CLI & voxup"
    node DocsSite: "743: Docs Pipeline, Playground & L10n"
    node DddClose: "744: Mutation Proofs & Zero Ratchet"
    ScanGate -> SecCrypto
    SecCrypto -> Compiler
    SecCrypto -> MensPlug
    Compiler -> OrchMcp
    OrchMcp -> DataSci
    OrchMcp -> TermCli
    MensPlug -> TermCli
    OrchMcp -> AxisGui
    MensPlug -> AxisGui
    DataSci -> AxisGui
    ScanGate -> DocsSite
    TermCli -> DocsSite
    AxisGui -> DddClose
    TermCli -> DddClose
    DocsSite -> DddClose
}
```

## 1. Root Cause: Blind Gates & Suppressions (Domain 7)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| TOESTUB `EnforceWarn` | `crates/vox-code-audit/src/engine.rs:477-481` | `BLIND_OR_BYPASSED_GATE` | Fails only on `Severity::Critical`, yet 0 of 68 detectors and 0 of 45 YAML rules emit `Critical`. |
| TOESTUB default roots | `crates/vox-code-audit/src/bin/toestub.rs:153-157` | `BLIND_OR_BYPASSED_GATE` | Scans only `crates/vox-repository` when invoked without explicit roots. |
| `HollowFnDetector` & `ReachabilityDetector` | `crates/vox-code-audit/src/detectors/hollow_fn.rs:208-351`, `reachability.rs:64-90` | `BLIND_OR_BYPASSED_GATE` | Treats 1-`let`/literal returns as real, scans TS line-by-line, skips `.vox`/`.svelte`, and checks only 1-statement intra-crate callers. |
| `vox-drift-check` in CI | `.github/workflows/ci.yml:63`, `crates/vox-drift-check/src/engine.rs:41-45` | `BLIND_OR_BYPASSED_GATE` | Built without `--features drift-typescript`, skipping 100% of `.ts`/`.tsx`/`.js`/`.jsx` files. |
| `vox-gui` Rust in PR CI | `.github/workflows/ci.yml:145-153` | `BLIND_OR_BYPASSED_GATE` | Strips `-p vox-gui` from PR CI; UI job runs only Node/Vitest/Knip/Playwright. |
| `semcov-gates` & `vox-rule-pack` | `crates/vox-audit/src/bin/semcov-gates.rs:1-64`, `crates/vox-rule-pack/src/bench.rs:99-103` | `BLIND_OR_BYPASSED_GATE` | `semcov-gates` runs in zero workflows; 14 zero-fixture rules auto-score `F1 = 1.0`. |
| `hardcoded-values-audit.mjs` | `tools/hardcoded-values-audit.mjs:918-947` | `BLIND_OR_BYPASSED_GATE` | Slices `raw.slice(0, 100)` per category before counting totals. |
| Nightly `.vox` & YAML gates | `scripts/quality/audit-workspace-health.vox:59-64`, `audit-telemetry.vox:96`, `.github/workflows/cr-l8-corpus-feedback.yml:124-184`, `vox-visus-audit.yml:41-47` | `BROKEN_WORKFLOW` | Linux nightly runs `cmd /c target\debug\vox.exe` swallowing failures; `process.exit(1)` commented out; missing `set +e` defaults empty `EXIT` to `2` (green); step `if:` evaluates before step `env:`. |
| Suppressions & synthetic reports | `crates/vox-code-audit/src/suppression.rs:25-31`, `contracts/reports/nightly-e2e-run-proof.v1.json:101-116` | `SUPPRESSION_DEBT` / `SYNTHETIC_PROOF_ARTIFACT` | `expires_after` is `#[allow(dead_code)]`; 301/304 `vox-arch-check: allow` lack reasons; 10/12 sampled proof JSONs have zero generators. |

## 2. Compiler, Codegen & Language Runtime (Domain 1)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| `@webhook` & `@auth` guards | `crates/vox-codegen/src/codegen_rust/emit/http.rs:208-332` | `PAPER_CODE_STUB` | `@webhook` never computes HMAC and skips timestamp checks via `.unwrap_or(true)`; `@auth` reads caller roles from server env var `VOX_AUTH_ROLES_CLERK`. |
| `actor`, `spawn`, `broadcast` | `crates/vox-codegen/src/codegen_rust/emit/durability_lower.rs:365-368`, `stmt_expr.rs:1009-1012,1418-1420` | `WIRED_BUT_FRAGILE` | Actor shell drops `_handle` immediately; `spawn` returns `JoinHandle<()>` instead of `ProcessHandle`; `broadcast` notifies a throwaway `SubscriptionManager::default()`. |
| `@scheduled`, `@live`, `@cache`, `@ai` | `main_boot.rs:235-248`, `http.rs:997-1052`, `vox_client.rs:358-516`, `ai_fixture/llm.rs:88-262` | `PAPER_CODE_STUB` | Sync `@scheduled` emits private non-async fn called `.await` from `main.rs`; realtime routes are unmounted and drop `_rx`/`_socket`; `@cache` is a no-op; `@subagent` returns router label `"inline"`. |
| Compiled `workflow` / `activity` | `durability_lower.rs:77-267` | `WIRED_BUT_FRAGILE` | Compiled workflows deserialize `EMBEDDED_HIR` back into the interpreter, leaving compiled Rust activities unreachable. |
| `--interp` & determinism lint | `crates/vox-compiler/src/eval/mod.rs:514-662`, `expr.rs:60-110`, `determinism_lint.rs:32-38` | `WIRED_BUT_FRAGILE` | Interpreter drops `const`/`state_machine`/`url`/`forall`/`@ai`; HOF builtins return `Null`; determinism lint skips bare names and transitive helpers. |
| Constrained gen & grammars | `crates/vox-grammar-export/src/ebnf.rs:68-124`, `tree-sitter-vox/grammar.js:35-215`, `pda.rs:173-185`, `earley.rs:41-166` | `PAPER_CODE_STUB` | Exported/tree-sitter grammars emit retired syntax; `PdaSampler` corrupts `TokenCache` on token 0; `EarleySampler` drops prior chart columns. |
| LSP, deploy, goldens, runtime | `vox-lsp/src/server.rs:78-90`, `vox-actor-runtime/src/gc.rs:5-58`, `builtins/mod.rs:2259-2636`, `examples/golden/counter_actor.vox:13-17` | `PAPER_CODE_STUB` / `FAKE_OR_SHALLOW_VERIFICATION` | LSP hover handles only hardcoded `"resolveArenaRound"`; `ActorHeap::allocate` drops `_value`; 375 lines of idle-game/unsigned-presign builtins; 5 `training_eligible: true` goldens contain only plain `fn` stubs. |

## 3. Orchestrator, MCP, LLM Egress & VCS/Forge (Domain 2)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| Missing `populi-transport` | `crates/vox-orchestrator-d/Cargo.toml:15-17`, `crates/vox-gui/Cargo.toml:23-25` | `SPLIT_BRAIN` | Daemon and GUI compile without `populi-transport`, linking empty `{}` `*_noop.rs` mesh/A2A pollers. |
| Unwired `v12.4` coordination | `pity_dispatcher.rs:153-420`, `project_jj_scheduler_tools.rs:161-174` | `DEAD_OR_ORPHANED` | `PityDispatcher`, `CrossRepoChangeStack`, `ProjectCoordinator`, `SingleFlightDedupBus`, `CrossTabIntentRegistry`, and `ConflictResolutionTask` have zero production callers. |
| Paper MCP & Concilium handlers | `t3_wave3_tools.rs:832-1025,1666-1680,1787-1814`, `gsd_tools.rs:215-337`, `placement.rs:48-85` | `PAPER_CODE_STUB` | `vox_call_mcp_lazy` echoes args; `vox_muse_pool_*` calls `mkdir` without `git worktree`; `vox_file_diff_and_diagnostics` checks `todo!(`; `vox_gsd_store_document` bypasses `scope_guard`; Concilium hardcodes `36`/`38` tok/s over `GET`. |
| Receipts, harness, memory | `dispatch.rs:526-548`, `runtime.rs:146-164`, `manager.rs:125-138` | `WIRED_BUT_FRAGILE` | `ToolReceiptLedger` marks failed calls valid; `AiTaskProcessor` runs at most 1 `@tool` line/phase; `MemoryManager` writes Rust `{:?}` into JSON columns. |
| LLM bridge & SSE | `llm_bridge/providers/gemini.rs:189-199`, `vox-openai/src/sse.rs:23-30` | `SPLIT_BRAIN` / `WIRED_BUT_FRAGILE` | Duplicate raw-`reqwest` stack defaults Anthropic to `:4000`; Gemini leaks thoughts on `MAX_TOKENS`; SSE corrupts split multi-byte UTF-8 chunks. |
| VCS, Forge & OpenClaw | `vox-git/src/bridge.rs:240-275`, `vox-forge/src/github.rs:342`, `vox-openclaw-runtime/src/runtime.rs:21-104` | `WIRED_BUT_FRAGILE` / `PAPER_CODE_STUB` | `GitBridge` crashes `EISDIR` on `feat/foo` and ignores `packed-refs`; `vox-forge` calls `POST` instead of `PUT` on `/merge`; `ArsRuntime` echoes `input`. |

## 4. MENS ML, Populi Mesh, Speech & Plugins (Domain 3)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| Synthetic 5-spoke eval | `vox-corpus/src/flywheel.rs:643-863`, `curriculum.rs:593-642`, `adapter_registry.rs:101-171` | `FAKE_OR_SHALLOW_VERIFICATION` | Loads no model: corrupts 19/25 golden strings to fake `24% -> 72% -> 100%`, simulates loss via `ln()`, and fabricates a 128-byte `[4,4]` `adapter.safetensors`. |
| Unwired `vox-populi` ML | `distributed_training/strategy/data_parallel.rs:75-115`, `llama_cpp_rpc.rs:44-50`, `generate.rs:98-127` | `PAPER_CODE_STUB` | Zero-tensor `Batch { batch_id }`; `[llamacpp-rpc stub]`; CUDA/Metal backends hardcode `Device::Cpu`; `sample_nucleus` always returns `argmax`. |
| vLLM, MLX, quantize, plugins | `vllm_lora.rs:424-625`, `export_mlx.rs:73-151`, `vox-quantize/src/engine.rs:197-209`, `mens-candle-metal/src/backend.rs:51-99` | `WIRED_BUT_FRAGILE` | In-memory `VllmLoraClient` + invented `"alora"` payload; untransposed PEFT passed to `mlx_lm.fuse`; missing `tokenizer.json`; `MlBackend` double-free / aliasing UB. |
| Sandbox, cloud keys & STT | `runner.rs:133-134`, `runpod_provider.rs:174-184`, `sherpa_model_config.rs:185-269`, `candle_whisper.rs:206-232`, `vox-tauri-stt/src/plugin.rs:24-31` | `WIRED_BUT_FRAGILE` / `PAPER_CODE_STUB` | `seccomp=unconfined`; master cloud API keys injected into pods; Sherpa joins nonexistent `encoder.onnx`; `unsafe { set_var }` race before lock; desktop `vox-tauri-stt` always returns `Err`. |

## 5. Vox Axis GUI, `apps/` & `clients/` (Domain 4)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| HITL diff & mock fallbacks | `NeedsYouSurface.tsx:150-169`, `conciliumDefaultSnapshot.ts:3-172`, `riverMath.ts:108-262`, `MensTrainingView.tsx:893-1197`, `LeaderboardArenaPanel.tsx:511-525` | `MOCK_FALLBACK_MASKING_BUGS` / `PAPER_UI_STUB` | Fabricated `PolicyGuard::strict_with_audit()` approval diff; idle 3-agent RTX 4090 swarm; modulo idle cache hits & infinite `+250 XP`; zero-crypto `"Verify Ed25519"` setter. |
| VUV & Playwright theater | `vox_src/ApprovalsView.vox:1-48`, `e2e/real-backend/realBackendServer.ts:471` | `E2E_MOCK_THEATER` | All 7 `.vox` files are 38–50 line header wrappers over TS `extern component`s; 0/77 Playwright specs boot Rust (8 Rust↔TS DTO mismatches masked). |
| Remote Axis lockout | `crates/vox-gui/src/remote/manifest.rs:314-327`, `backend.rs:94-117`, `command-backends.v1.yaml` | `WIRED_BUT_FRAGILE` | Missing `"predict"` breaks unit test; `class: host` helpers lock out 16/31 daemon surfaces; `Backend::Remote` drops `permission_mode`. |
| `clients/` & `apps/` sprawl | `clients/runtime-web/src/runtime.ts:25-40`, `clients/runtime-rn/src/runtime.ts:240-262`, `apps/editor/vox-vscode/src/agents/AgentController.ts:36-44` | `DEAD_OR_ABANDONED_APP` / `WIRED_BUT_FRAGILE` | 16 nonexistent `vox_runtime_*` IPC calls; 5 `uniffiNotWired` RN throws; VS Code parses `data.msg_type` instead of `data.type`. |

## 6. KB, Search, DB, Scientia, Publisher & Gamify (Domain 5)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| Fake ModernBERT & PPR | `vox-actor-runtime/src/llm/embed.rs:27-127`, `vox-search/src/execution.rs:429-467` | `HEURISTIC_PRETENDING_TO_BE_ML` | 256-dim FNV-1a hash seeded with `"Alibaba-NLP/gte-modernbert-base"`; 1-hop SQL labeled `ppr_hop`. |
| Scholarly forgery & XSS | `vox-scientia/src/review_flow.rs:2356-2533`, `findings_site/render.rs:117-120`, `vox-publisher/src/publisher/mod.rs:97-395` | `FAKE_OR_SHALLOW_VERIFICATION` / `PAPER_CODE_STUB` | Fake `10.48550/arXiv.*` DOIs and Josiah Carberry ORCID upserted into `knowledge_nodes`; stored XSS; 9/11 fake social channels (`HackerNews` returns `Success`). |
| Research self-entailment | `vox-research-shim/src/research/pipeline.rs:415-560,1430-1495` | `FAKE_OR_SHALLOW_VERIFICATION` | Claims extracted pre-synthesis from snippets and checked against themselves; citation audit discards `answer` text. |
| `VoxDb` & Ludus brick bomb | `vox-db/src/store/open.rs:585-640`, `vox-gamify/src/db/helpers.rs:6-18`, `verified_leaderboard.rs:132-262`, `challenge.rs:97-130` | `WIRED_BUT_FRAGILE` / `PAPER_DB_SCHEMA` | `DbConfig::Remote` never calls `db.push()`; `apply_ludus_migrations` never runs in prod yet stamps `1000..=1020` bricking `VoxDb::migrate`; zero-crypto leaderboard verifier; file-ignoring XP grants. |

## 7. CLI, Terminal, Security, Secrets & `voxup` (Domain 6)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| Rename corruption | `vox-config/src/inference.rs:48`, `operator_registry.rs:1038` | `WIRED_BUT_FRAGILE` | `"VOX_INFERENCE_PROFILE"` corrupted to `"vox_populi::inference_PROFILE"` across 4 crates. |
| Keychain & crypto hazards | `vox-secrets/src/sources/auth_json.rs:322-405`, `telemetry_spool.rs:644-652`, `auth.rs:110`, `secrets.rs:812-826`, `facades.rs:117`, `openrouter.rs:85-97` | `SECURITY_OR_TEST_HAZARD` | Tests pollute real OS Keychain and Windows consent; `vox auth unlock` dies in `OnceLock`; Ed25519 bytes cast to X25519; `SymKey` derives `Debug`; OAuth skips missing `state`. |
| `vox share`, `voxup`, `vox-term` | `binary_cache.rs:29-145`, `voxup/src/uninstall.rs:306-352`, `vox-terminal-core/src/commands.rs:73-224`, `vox-term/src/ui/blocks.rs:18-49` | `BROKEN_DISTRIBUTION_OR_URL` / `PAPER_CODE_STUB` | `vox share` executes untarred macOS `.tgz` (`ENOEXEC`); `voxup rollback` never updates `~/.vox/bin/vox`; terminal `?prompt` echoes router text and `/clear`/`/compact` mutate nothing; shared un-reset `VtGrid`. |

## 8. Docs Pipeline, `voxlang.org` & L10n (Domain 8)

| Surface | Citation | Classification | Verified Defect |
|---|---|---|---|
| Poisoned doc cache & blindspots | `llm-verify-cache.v1.json:5-75`, `llm_verifier.rs:283-290`, `extractor.rs:220-269` | `INCOMPLETE_PIPELINE_FIX` | `LlmVerifyCache::get()` skips validation, returning pre-`v9.1` self-citing `"verified"` entries; `<id>` CLI commands, `--flags`, and 438 snake_case `vox_*` MCP tools bypass drift checks. |
| Paper islands & `/download/` | `VoxPlayground.astro:1-41`, `VoxLeaderboardArena.astro:369-382`, `download.astro:14-216` | `CANNED_DEMO_OR_PAPER_UI` | Playground runs zero `.vox` code and drops `initialCode` across 24 tutorials; leaderboard checks `.length === 128` on fake hex; `/download/` serves broken `curl \| sh` and 404 links. |
| `v12.2` locale links | `docs/i18n/ja/index.mdx:28` | `WIRED_BUT_FRAGILE` | Frontpage links omit `/<locale>/` prefixes, ejecting visitors back to English on first click; Astro islands are English-only. |

## 9. Two-Cycle DDD Reconciliation Summary (`v13.0`)

The full Milestone `v13.0` workstream lives under `.planning/workstreams/reality-and-ddd-closure-v130/` (`Phases 735–744`, `81` traceable requirements). Two adversarial fresh-context DDD passes (single-model `47122ad3` + OpenAI Codex CLI `codex-cli 0.175.0` `gpt-6-luna` `01a2c54c-bd0b-7da2-ba17-518d5259a6cd`) enforced these structural guardrails:
1. Keep `L0` `vox-db-types` pure data, keep `vox-secrets` within `36/36` `max_dependents`, route all hashing strictly through `vox-crypto` (never `vox-foundation`), and load L4 `cdylib` plugins (`nvml-probe`, `runtime-wasm`) dynamically through `vox-plugin-host`.
2. Route neural embeddings out-of-core via `vox_actor_runtime::llm::llm_embed` (honoring `D-09` no-Candle-in-L0-L3) and serve `<VoxPlayground />` via stateless `POST https://eval.voxlang.org/v1/eval`.
3. Use a dedicated Linux `gui-rust` PR job (leaving the 30-min `ui` job focused on TS/Vitest/Playwright), collision-resistant shrink-only ratchet keys rejecting both new findings and stale entries, unified workstream slug `reality-and-ddd-closure-v130`, and explicit `BLOCKED_EXTERNAL` stop conditions.
