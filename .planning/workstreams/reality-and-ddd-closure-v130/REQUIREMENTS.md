# Requirements: Full-Repository Reality Audit, Anti-Laziness Gate Closure & End-to-End Feature Build-Out (`v13.0`)

**Workstream:** `reality-and-ddd-closure-v130`  
**Phases:** `735–744`  
**Defined:** 2026-12-29  
**Core Value:** Close every blind CI gate, paper stub, synthetic proof artifact, and silent mock fallback uncovered across all 8 repository domains — building out and E2E-verifying advertised capabilities under strict two-cycle Doubt-Driven Development (`DOUBT-RECONCILIATION.md`).

## v1 Requirements

### Stage 1: Deep Anti-Laziness Scanners & Shrink-Only CI Ratchet (`SCAN`)

- [ ] **SCAN-01**: Provision clean isolated worktree branched from a pinned committed SHA using unified slug `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=reality-and-ddd-closure-v130` (`scripts/worktree-setup.vox`), fix `ToestubRunMode::EnforceWarn` (`crates/vox-code-audit/src/engine.rs:477`) so `Error` and `Warning` fail, and enforce a shrink-only ratchet keyed on `(canonical_path, scope_path, symbol_name, rule_id, content_fingerprint_blake3)` that fails on (a) new findings, (b) stale entries whose finding no longer reproduces, and (c) net growth without an owner-authorized `--epoch-note` bump.
- [ ] **SCAN-02**: Fix `toestub` default `roots` (`crates/vox-code-audit/src/bin/toestub.rs:153`) to scan workspace `crates/`, add `Language::Vox` and `.svelte` coverage to `stub`/`empty_body`/`hollow_fn`, upgrade `HollowFnDetector` to detect single-`let`/literal-struct stubs and multi-line TS/TSX fallback arrays, and add cross-crate zero-production-caller reachability derived from **all** `kind = "binary"` roots in `docs/src/architecture/layers.toml` (including `vox-langtool` and `vox-cargo-shim`) plus explicit allowlists for plugin ABI exports, Tauri commands, MCP dispatch, and generated codegen calls.
- [ ] **SCAN-03**: Fix `vox-rule-pack/src/bench.rs:81-107` to fail on zero-fixture rules (instead of awarding `F1 = 1.0`) and execute `MatchKind::MultilineRegex` properly; enforce `expires_after` and `-- <reason>` on newly added/modified `vox-arch-check: allow`, `drift-allow`, and bare `toestub-ignore` directives; and re-key `semcov-gates` baselines using collision-resistant scope+fingerprint identity.
- [ ] **SCAN-04**: Run live `vox-arch-check` in the isolated worktree, reconcile every actual failure (verifying whether `v122-unified-l10n-verification.v1.json`'s 1 inversion + 6 `raw-git-exec` errors still reproduce vs. stale report), and wire `vox-arch-check`, `--bin toestub`, `--bin semcov-gates`, `vox-drift-check --features drift-typescript`, `vox ci script-hygiene`, and standalone `--manifest-path crates/vox-cargo-shim/Cargo.toml` checks into PR/Nightly CI.
- [ ] **SCAN-05**: Add a dedicated Linux `gui-rust` PR job in `.github/workflows/ci.yml` (`libasound2-dev`, Node+pnpm `ui/dist` build, `.github/actions/stage-tauri-sidecars`, `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1`, `<= 30m` cap; `cargo gui-check` on Windows), keeping the existing `ui` job focused on typecheck/Vitest/Knip/Playwright.
- [ ] **SCAN-06**: Expand `crates/vox-gui/ui/src/components/surfaces/__guards__/honestyScan.ts` to catch `DEFAULT_SNAPSHOT` / `FALLBACK_*` / synthetic metric formulas in production surfaces, and add Rust→TS DTO schema snapshot parity tests preventing `tauriMock.ts` drift from `#[derive(Serialize)]` structs.
- [ ] **SCAN-07**: Fix `cr-l8-corpus-feedback.yml` (`set +e` before `EXIT=$?`), `scripts/ci/test-health.mjs` (parse all `[profile.ci-gate]` exclusions + pass `--min-score` in `ci.yml`), `scripts/quality/audit-workspace-health.vox` (cross-platform `vox` invocation failing closed on Linux), and `scripts/quality/audit-telemetry.vox` (uncomment `process.exit(1)`).
- [ ] **SCAN-08**: Remove `Pollinations.ai` silent code egress and `curl -o NUL` bug from `vox-code-audit`, route LLM code-review CLI execution exclusively through `vox-cli` (`crates/vox-cli/Cargo.toml:217` — NOT `vox-cli-review`, which lacks `vox-actor-runtime`), and retire dead `ai_analyze.rs`, `hollow_fn_rust.rs.draft`, `scripts/bench-build.sh`, `vox-visus-audit.yml`, and 6 stub `.vox` scripts with synchronized `scripts-pass-baseline.txt` / inventory updates.

### Stage 2: Security, Hermetic Vaults, Crypto & HITL Integrity (`SEC`)

- [ ] **SEC-01**: Enforce per-process `#[ctor]`/`#[dtor]` `TempDir` `VOX_HOME` + `VOX_SECRETS_KEYRING=off` test isolation across `vox-secrets` (`auth_json.rs`, `vox_vault.rs`), `vox-cli` (`telemetry_spool.rs` including Windows `%APPDATA%`), and downstream tests (never static `.cargo/config.toml` `[env]`); purge stray `.vox/clavis_vault.db` artifacts.
- [ ] **SEC-02**: Replace `#[derive(Debug)]` on `vox-crypto::SymKey` with redacted `Debug` + `ZeroizeOnDrop`, zeroize decrypted signing-key buffers in `vox-identity/src/storage.rs`, and add version-prefixed `v2` BLAKE3-KDF (`derive_key` binding ephemeral+static X25519 public keys) in `seal`/`open` and `pairing_x25519` while preserving `v1` decrypt compatibility.
- [ ] **SEC-03**: Eliminate prohibited direct `sha2`/`sha3`/`blake3` imports (including `vox-cli-review/Cargo.toml:14` and all crates flagged in the audit) by routing application hashing strictly through **`vox-crypto`** (never `vox-foundation`), keeping `L0` `vox-db-types` pure-data newtypes, and injecting resolved secrets from L3/L5 callers already holding `vox-secrets` (`36/36` fan-in ceiling). Escalate any strictly unavoidable new `-> vox-crypto` edge as a `USER-AUTHORIZED-ONLY` `crate-edges.allow.v1.json` proposal.
- [ ] **SEC-04**: Build out authenticated X25519 `vox secrets sync --mesh` + receiver `unseal` using registered X25519 public keys (replacing the broken Ed25519-to-X25519 byte cast).
- [ ] **SEC-05**: Fix `vox-oauth-pkce/src/openrouter.rs` missing-`state` CSRF bypass (`q.state.as_deref() != expected.as_deref()`); switch `vox auth init/unlock` and `vox login` to `dialoguer::Password`, and replace dead per-process `OnceLock` unlock with daemon-IPC session unlocking.
- [ ] **SEC-06**: Remove `--security-opt seccomp=unconfined`, drain stdout/stderr concurrently, and enforce real kill-on-timeout in `SandboxedSkillRunner`; wire `opts.resource_args()` once in both `PodmanRuntime::run` and `DockerRuntime::run`; move RunPod/Vast pod termination to a host-side/ephemeral-token watchdog so master cloud API keys are never injected into community containers.
- [ ] **SEC-07**: Enforce `scope_guard::WRITE_TOOLS` and `is_path_quarantined` on `vox_gsd_store_document` and all MCP write tools; eliminate the fabricated `PolicyGuard::strict_with_audit()` git diff fallback in `NeedsYouSurface.tsx:150-169`.
- [ ] **SEC-08**: Eliminate unsynchronized `unsafe { std::env::set_var }` in `vox-plugin-speech/src/backends/candle_whisper.rs` by threading `language_override` directly into `transcribe_pcm_internal`.

### Stage 3: Compiler, Codegen, Runtime & Constrained Decoding (`COMP`)

- [ ] **COMP-01**: Fix native `actor` lowering to return `ProcessHandle` instead of dropping `_handle`, lower `spawn` to `ProcessHandle` with typed `.send`/request-reply, pass shared `Arc<SubscriptionManager>` into `broadcast`, and abort running sibling tasks on `Supervisor` `OneForAll`/`RestForOne` restarts.
- [ ] **COMP-02**: Fix app-mode `@scheduled` (`pub`, conditional `.await`, `Result` propagation, cron parsing in `duration_literal.rs`) and add a compiled Rust `activity` dispatch table in `WorkflowHost` so native workflows invoke real compiled activities.
- [ ] **COMP-03**: Implement constant-time HMAC-SHA256 + fail-closed timestamp verification in `@webhook` (`http.rs`) and real token/JWT claim verification in `@auth` (never reading caller roles from server env vars).
- [ ] **COMP-04**: Mount real Axum SSE/WebSocket `Stream[T]`, `Channel`, and `/api/query/<name>/stream` (`@live`) routes strictly inside `http.rs` (honoring `no-axum-in-generated-app-emit`), wire Tauri `Channel<T>` streaming, and implement client/server `@cache` TTL + tag invalidation.
- [ ] **COMP-05**: Implement real `@ai` lowering (`@subagent` prompt dispatch, `@search` JSON serialization, `@ensure(fallback)` arity/async matching).
- [ ] **COMP-06**: Pin Turso app codegen to SQLite dialect, guard FTS5 triggers/vector index DDL with `PRAGMA compile_options` checks for Turso `0.6`, and un-ignore the 4 table DSL tests in `vox-codegen/src/codegen_rust/mod.rs`.
- [ ] **COMP-07**: Achieve `--interp` parity for `const`, `state_machine`, `url`, `forall`, `@ai`, and `VoxValue::BuiltinFn` higher-order builtins (`[1,2,3].map(str)`), unify transitive capability/effect-based `workflow` determinism linting, and reconcile `feature_matrix.rs` honestly.
- [ ] **COMP-08**: Update `vox-grammar-export` (`ebnf.rs`, `compact_prompt.rs`) and `tree-sitter-vox/grammar.js` to Vox 0.7 bare-keyword syntax, and rebuild `vox-constrained-gen` Earley/PDA samplers (fixing `TokenCache`, left-recursion overflow, chart column retention, and post-sample `observe_token`).
- [ ] **COMP-09**: Implement HIR `DefMap` hover, go-to-definition, `did_close`, and UTF-16 positions in `vox-lsp`; fix `vox-langtool build` standalone deps, `vox-rn-codegen` (`0.7.0` + `splash.png`), and `vox-deploy-codegen` (absolute `ExecStart`, binary SCP, `nginx.conf`, `replicas`, `vox-http-client` Coolify calls).
- [ ] **COMP-10**: Rewrite the 5 plain-`fn` actor/webhook/workflow golden examples using real constructs + `@test`s, add un-ignored app-mode (`generate`) compile+execute integration tests, and retire zero-storage `gc.rs`, 375-line idle-game/unsigned-presign builtins, 5 unlinked `.rs` files, `rolldown_adapter.rs`, and `vox-codegen-ts/src/schema/`.

### Stage 4: Orchestrator, Single-Funnel LLM Egress & Live `jj`/Pity/MCP (`ORCH`)

- [ ] **ORCH-01**: Enable `populi-transport`, `token-counting`, and `jj` features in `vox-orchestrator-d` and `vox-gui` with boot-profile tests proving live pollers (not `*_noop.rs`) link.
- [ ] **ORCH-02**: Wire `PityDispatcher`, `ProjectCoordinator`, `CrossRepoChangeStack`, `SingleFlightDedupBus`, `CrossTabIntentRegistry`, `ConflictResolutionTask`, and a pooled `JjActorHandle` into live `Orchestrator`/`ServerState` task dispatch and TCP `orch.tool_call` integration tests.
- [ ] **ORCH-03**: Collapse `vox-orchestrator-mcp/src/llm_bridge/providers/*` and `vox-gamify/src/ai/` onto `vox_actor_runtime::llm` + `vox-llm-egress` (retiring default-on `Pollinations.ai` egress).
- [ ] **ORCH-04**: Fix `vox-openai/src/sse.rs` raw-byte line buffering before UTF-8 decode and `"data:"` prefix handling, `measured.rs` `http_client_for_request` loopback proxy bypass, Gemini `MAX_TOKENS` thought-only error + `thoughtsTokenCount`/`cachedContentTokenCount`, Anthropic direct messages + `cache_control`, and `VoxLocal` `:11435`.
- [ ] **ORCH-05**: Upgrade `AiTaskProcessor` to native multi-turn structured tool calling with real provider `Usage` token/cost accounting.
- [ ] **ORCH-06**: Persist `ToolReceiptLedger` (adding `succeeded`, `task_id`, `tool_name`, `call_args_hash`), transcript edits/compactions, `quarantined_paths`, and `vox_config_set` to `VoxDb`; fix Hopper 0-agent auto-spawn and `MemoryManager` `serde_json::json!` + `Handle::try_current()`.
- [ ] **ORCH-07**: Wire `vox_call_mcp_lazy` to execute real external MCP tool calls, `vox_file_diff_and_diagnostics` to invoke real compiler/LSP diagnostics, `vox_gsd_plan_phase`/`execute_phase` to generate/submit real DAG tasks, and `Concilium` pilot actions (`POST`-only) to live `Orchestrator` calls without hardcoded `36.0`/`38.0` tok/s.
- [ ] **ORCH-08**: Migrate `vox-git` `GitBridge` from manual loose `.git/refs` reads to `gix::Repository` (fixing `packed-refs` and slashed branch `EISDIR`), and fix `vox-forge/src/github.rs` (`PUT /merge`, `merged_at` detection, `PATCH` status check) backed by `wiremock` HTTP-method tests.
- [ ] **ORCH-09**: Build out real `vox-openclaw-runtime` `ArsRuntime` execution + reconnectable WebSocket client (fixing `http_ok` on 4xx/5xx and keeping `vox ars run` green).
- [ ] **ORCH-10**: Retire legacy empty-memory `vox_workspace_*`/`CasFallback` (migrated to `vox_jj_*`), empty-`mkdir` `vox_muse_pool_*`, `vox_pr_review_guide`, and `socrates` unscoped `cargo check` subprocess with atomic `operations-sync --write` and `retired-surfaces.v1.yaml` sync.

### Stage 5: MENS ML, Real Eval, Serving, Oratio STT & Plugins (`MENS`)

- [ ] **MENS-01**: Replace raw-pointer `MlBackend` handles with a mutex-guarded handle registry (fixing double-free and `&mut` aliasing UB) and fail closed on missing/mismatched `artifacts-sha3` in `vox-plugin-host`.
- [ ] **MENS-02**: Fix `vox plugin install --path` `target/release` resolution, `"oratio" <-> "vox-plugin-speech"` lookup/freshness mapping, `[plugin.payload]` TOML parsing in `vox plugin publish`, and `0.7.0` sync across `vox-plugin-skill-*/Plugin.toml`.
- [ ] **MENS-03**: Load `vox-plugin-nvml-probe` dynamically via `vox-plugin-host` in `ProbePipeline` (zero L3→L4 compile dep) and enumerate all `/proc/driver/nvidia/gpus/*` devices on Linux.
- [ ] **MENS-04**: Replace fake 19/25 string-corrupting `run_before_after_five_spoke_evaluation`, `ln()` loss simulator, and 128-byte dummy `adapter.safetensors` fabricator with real `eval-spoke` checkpoint inference; update `vox-eval` to Vox 0.7 + `vox-jsonschema-util` + fail-closed `check_bfcl`.
- [ ] **MENS-05**: Wire real HTTP `/v1/load_lora_adapter` + guided decoding in `VllmLoraClient` (removing invented `"alora"` payload and `VOX_GRAMMAR_FILE`), and build transposed Candle/PEFT→MLX adapter conversion in `vox mens export-mlx` tested on real tensor shapes (not `--dry-run`).
- [ ] **MENS-06**: Copy `tokenizer*.json` in `vox-quantize`, auto-detect Metal vs CUDA in `vox mens dogfood` / `vox train --provider local`, and align `vox-quantize` output loading with active serving plugins.
- [ ] **MENS-07**: Fix Sherpa-ONNX `.int8.onnx` / `tiny.en-*.onnx` resolution with file-existence checks, enable `vox-speech/stt-sherpa` on `vox-ml-cli` (keeping `vox-cli` at `49/50` deps), target-gate `candle-core/metal` on `cfg(target_os = "macos")` in `vox-plugin-speech` with pinned HF commit SHAs, detect WAV/MP3 vs raw PCM in `vox oratio serve`, and wire desktop `transcribe` inside `vox-tauri-stt` (bridging to `vox-speech`).
- [ ] **MENS-08**: Load `vox-plugin-runtime-wasm` dynamically via `vox-plugin-host` for MCP skill sandboxing (preserving ADR-048 `--caps` for `.vox` scripts); remove orphaned `harness_before_after.rs` and the 2 unused `patches/` dirs (`candle-kernels-0.9.2`, `webview2-com-sys-0.38.2`), keeping the 5 active `[patch.crates-io]` patches intact.

### Stage 6: DB Sync, Out-of-Core Neural Embeddings, Honest Scientia & Gamify (`DATA`)

- [ ] **DATA-01**: Implement `db.push().await` write-through + graceful shutdown flush in `VoxDb` for `DbConfig::Remote` / `EmbeddedReplica`, replace 19+ `last_insert_rowid()` races with `INSERT ... RETURNING id`, and restrict `VoxDbPool` strictly to file-backed local WAL (never `:memory:` or `Remote`).
- [ ] **DATA-02**: Filter `codex_legacy::LEGACY_EXPORT_TABLES` against `sqlite_master` inside atomic `GuardedConnection::transaction`, and reconcile the 11 active unused baseline tables with `vox-db/legacy-import` + `sql-surface` `ssot-drift`.
- [ ] **DATA-03**: Remove the 256-dim FNV-1a `"Alibaba-NLP/gte-modernbert-base"` hash masquerade in `vox-actor-runtime/src/llm/embed.rs`; route real dense embeddings out-of-core via `vox_actor_runtime::llm::llm_embed` (`oMLX`/`VoxLocal`/`Ollama`/OpenRouter `openai/text-embedding-3-small`, honoring `D-09` no-Candle-in-L0-L3) with explicit `lexical_bm25_only` status offline.
- [ ] **DATA-04**: Add `mtime`-cached graph loading for PPR + preserved Leiden community IDs in `lod.rs`; fix `kb_rewrite_guard` per-number verification, `kb_staleness` frontmatter `category` horizons, and add an integration test enforcing `contracts/kb/eval/` against `contracts/kb/retrieval-baseline.v1.json`.
- [ ] **DATA-05**: Decompose and NLI-verify claims on the **post-synthesis `answer`** in `run_research`, wire `gate::audit_inline_citations_against_spans`, and remove lexical `Supported` short-circuiting pretending to be neural NLI.
- [ ] **DATA-06**: Bind `advance_publication_stage_in_db` strictly to real `ZenodoAdapter`/`OpenReviewAdapter`/arXiv bundle outputs gated by `ExternalEmissionGate::verify` using `vox_crypto::compliance_hash` (SHA3-256, replacing FNV-1a), purging fake `10.48550/arXiv.*` DOIs, Josiah Carberry ORCID (`0000-0002-1825-0097`), RAG self-poisoning, and `autofill_missing_sections`.
- [ ] **DATA-07**: Sanitize `findings_site` HTML against stored XSS; fix `chronofact` (`chrono`), Ed25519-signed `PreregistrationV1`, prior-art abstract fetching, Crossref XML validity, `syndicate` token digest binding, explicit `NotImplemented` on unbuilt social channels (removing fake `HackerNews` `Success`), and OS-sandboxed `run_replay` (retiring unsandboxed `micro_benchmark.rs`).
- [ ] **DATA-08**: Un-brick existing Ludus DBs by deleting `schema_version BETWEEN 1000 AND 1020` *before* `MAX(version) > BASELINE_VERSION` in `VoxDb::migrate`, fold live V7–V27 Ludus tables/columns into `gamification.sql` + `PRAGMA table_info`-guarded `ALTER TABLE`s, and remove `apply_ludus_migrations`'s `1000+i` writes.
- [ ] **DATA-09**: Implement real `vox-crypto` Ed25519 + BLAKE3 row-chain verification in `VerifiedLeaderboardSnapshotV1`, verify battles/quests via `vox-cli-research`/MCP audit boundary (zero `vox-gamify -> vox-code-audit` edge; remove caller `success: bool` and file-ignoring `challenge_submit`), and persist shop companion slots/quest rerolls.

### Stage 7: Vox Axis Desktop/Remote GUI, Stateful VUV & Real-Backend Playwright E2E (`GUI`)

- [ ] **GUI-01**: Add `"predict"` to `REMOTE_ROUTED_DAEMON_MODULES` (`manifest.rs`), decoupling optional `class: host` helpers from 16 daemon surfaces in `command-backends.v1.yaml` with per-button host degradation so `chat`, `dashboard`, `approvals`, `needs-you`, `flow`, `memory`, `research`, and `skills` function in Remote Axis (`vox serve`).
- [ ] **GUI-02**: Forward `permission_mode` on `Backend::Remote`, route `get_model_leaderboard` via `/api/v2/models/leaderboard`, move `/concilium/action` to non-retried `POST`, query live MCP servers in `mcp_servers_status`, and probe real host VRAM/RAM in `read_live_telemetry`.
- [ ] **GUI-03**: Supervise long-running MENS training jobs through daemon/PTY sessions instead of oneshot `execute_command`, emit governance-compliant frontmatter in `save_research_doc`, and unify `OratioStudioView` Push-to-Talk onto `commands::mic`.
- [ ] **GUI-04**: Purge all synthetic fallback datasets/metrics from 11 Axis surfaces (`NeedsYouSurface`, `ConciliumView`, `HarnessRiverPanel`/`riverMath.ts`, `MensTrainingView`, `MensCorpusStudioPanel`, `LeaderboardArenaPanel`, `SubAgentsView`, `ExplorerView`, `ChatCvFlywheelReceipt`, `WorkbenchPrimitivesPilotCard`, dead `synthesizeFallbackComputeNodes`).
- [ ] **GUI-05**: Upgrade 3 `crates/vox-gui/vox_src/*.vox` headers into genuine stateful, query-driven VUV v2 views (with real table/form bodies) and update `crates/vox-gui/README.md` accuracy.
- [ ] **GUI-06**: Implement backing `vox-runtime` Tauri commands for `clients/runtime-web` (or scope the `VoxRuntime` interface honestly) and run runtime tests for `clients/runtime-rn`.
- [ ] **GUI-07**: Repair `apps/editor/vox-vscode` (`package.json` deps/`pnpm`, `data.type` + bearer WS auth, `vox_gamify_profile`, unit tests), `apps/vox-mental-tracker` (`pretest` build + named error ADTs), and `apps/marquee/{chat,todo-auth}` (real `db.*` queries); retire `apps/experimental/visualizer` (updating `nightly.yml:1568`) and `apps/interop/marquee_app`.
- [ ] **GUI-08**: Replace fake `realBackendServer.ts` (`40 + 2`) with a real spawned `vox serve` / `vox-orchestrator-d` process in `real-backend-journeys.spec.ts` (dedicated CI job consuming prebuilt `linux` artifacts) and retire deleted `e2e/coderabbit.spec.ts` + stale `tauriMock.ts` arms.

### Stage 8: Scriptorium Terminal, CLI Surfaces & `voxup` Distribution (`CLI`)

- [ ] **CLI-01**: Wire `vox-terminal-core` `?prompt`/`/ai`/`/ask` through `vox-orchestrator` bridge (zero new `vox-terminal-core -> vox-actor-runtime` edge) and wire `/clear`, `/compact`, `/model`, and `/budget` directly to `Session` state.
- [ ] **CLI-02**: Fix `vox-term` per-block `VtGrid::reset()`, bottom-anchored scrollback, non-blocking PTY submit, `[shell]` default input mode, and wire `Palette`, history, and completions (removing unused `reedline`/`nucleo` deps if not wired).
- [ ] **CLI-03**: Restore `"VOX_INFERENCE_PROFILE"` (fixing corrupted `"vox_populi::inference_PROFILE"`) across all 4 crates and remove the `"pseudo-key"` rationalization in `operator_registry.rs:1038`.
- [ ] **CLI-04**: Fix `vox share` (untar macOS `cloudflared.tgz`, emit `Set-Cookie` on `?vox_share_token=`, 256-bit constant-time token check, port-readiness wait, bundle backend-only error handling, real behavioral unit tests).
- [ ] **CLI-05**: Fix `vox doctor` (ungate `--json`, mark workspace-local checks optional, check `data_local_dir()/vox/plugins`, fix dead remediations), `vox plan status` (real `VoxDb` lookup), `vox repair` (`vox_actor_runtime::llm` + stderr progress), and `vox init`/`play`/`vox-project-scaffold` (compiler-checked templates).
- [ ] **CLI-06**: Run two-layer redaction on `vox telemetry enqueue`, delete duplicate uploader in `telemetry_spool.rs` in favor of `vox_telemetry_otlp::upload`, and move `account.subject_id` into `resource.attributes`.
- [ ] **CLI-07**: Fix `scripts/install.{sh,ps1}` (`--tag`/`--channel` forwarding, tag regex validation in `install.ps1`) and `voxup` (pre-mutation asset verification, real binary re-linking in `rollback`, preserved tier/channel/ML metadata in `update`, `artifacts-sha3` stamping on `--ml`); delegate `vox upgrade` to `voxup update`.
- [ ] **CLI-08**: Repair `Dockerfile`, `Dockerfile.populi`, `populi-entrypoint.vox`, and `docker-compose.yml` (`:3921`, `mcp-server`); build out git dependency fetching in `vox sync`; gate remote VoxPM HTTP publish/search behind explicit experimental registry config; retire dead `vox openclaw serve` (`vox-gateway`), `vox ars share`, and `docker-telemetry.yml`.

### Stage 9: Docs Pipeline Truth, Live `<VoxPlayground />` & 7-Locale L10n (`DOCS`)

- [ ] **DOCS-01**: Validate `LlmVerifyCache::get()` on read and purge pre-`v9.1` self-citing `"verified"` entries from `llm-verify-cache.v1.json`; reset seeded `bot-metrics.v1.json` to `0` and add interactive `vox audit docs --review-golden` CLI for human-only attestation (never setting `human_attested_by` as an agent).
- [ ] **DOCS-02**: Close all 5 `extractor.rs`/`resolver.rs` blindspots (parameterized `<id>` CLI verb prefixes, `--flags`, snake_case `MentionKind::McpTool`, `impl` items, narrowed `is_descriptive_context`), and extend scanning to `docs-astro/src/data/*.ts` and `docs/i18n/**`.
- [ ] **DOCS-03**: Fix `--refresh-freshness-ledger` (live Git `HEAD` + `existing.as_ref()`), remove fake fallback anchors in `ledger.rs`, use `vox-graph-reader` AST spans in `openwiki.rs`, and reconcile `docs-reality-audit/` with `ssot-drift`.
- [ ] **DOCS-04**: Wire `<VoxPlayground />` to stateless `POST https://eval.voxlang.org/v1/eval` (`vox run --interp --caps deterministic`, preserving `10 Mbps LCP <= 350 ms`) and honor `Astro.props.initialCode` across all 24 English + localized `.mdx` tutorial pages.
- [ ] **DOCS-05**: Wire real WebCrypto `crypto.subtle.verify('Ed25519', ...)` + working `7D/30D/Season/All-Time` filters in `<VoxLeaderboardArena />` (clearly flagging offline/unseeded snapshots), gate `/download/` honestly until published release assets exist, bundle Mermaid locally (no `cdn.jsdelivr.net`), fix `trust-signals.spec.ts`, and retire unused `<VoxSubsystemsCarousel />`.
- [ ] **DOCS-06**: Rewrite internal links in `docs/i18n/<locale>/**` to preserve `/<locale>/` prefixes for translated slugs, localize frontpage Astro island chrome strings, run `vox-doc-pipeline` doctests on `docs/i18n/`, and test a real untranslated fallback banner in `l10n-locales.spec.ts`.
- [ ] **DOCS-07**: Fix flagship doc untruths (`vox mens eval-collateral-damage`, `vox scientia publication-discovery-refresh-evidence`, `hello_tasks.vox` `fn main()`, `stability.md` 4-grade table, `cli.md`, `installation.md`, `expl-architecture.md`, `mens-training.md`, `.vox/repositories.yaml` schema), add `0.7.0` + tool/surface count CI parity, and make `cross-repo-parity` report explicit `SKIPPED` when no external sibling repos are present.

### Stage 10: DDD Full-Repo Re-Audit, Mutation Proofs & Zero-Ratchet Closure (`DDD`)

- [ ] **DDD-01**: Execute an explicit mutation matrix against every Phase 735 scanner/gate across Rust, TS, TSX, Svelte, and Vox covering: duplicate scoped symbols, unsupported syntax, renamed files, missing graph roots, expired/unreasoned suppressions, stale-baseline reintroduction, multi-line hollow bodies, and zero-fixture rules — confirming fail-closed exit `1` and zero false bypasses.
- [ ] **DDD-02**: Burn all shrink-only ratchets (`toestub`, `semcov-gates`, suppressions, `honestyScan`) to `0` and promote global `EnforceStrict` across PR and Nightly CI.
- [ ] **DDD-03**: Verify green hosted CI shards plus targeted live smoke proofs (app-mode `.vox` apps, Local+Remote Axis Playwright, 2-node QUIC mesh, MENS QLoRA→`eval-spoke`→MLX, Oratio STT, `voxlang.org` Playground), recording `BLOCKED_EXTERNAL` honestly for any unavailable external host/credential.
- [ ] **DDD-04**: Complete cross-model DDD reconciliation (`codex exec --sandbox read-only`) + 5-axis `/gsd-code-review --fix` + STRIDE security audit (`threats_open: 0`).
- [ ] **DDD-05**: Regenerate schema-validated `docs/src/architecture/repo-wide-reality-and-ai-laziness-audit-2026.md` from live gate outputs and archive Milestone `v13.0` cleanly.

## Out of Scope

| Feature / Action | Reason |
|---|---|
| `vox-compiler` compiled to `wasm32-unknown-unknown` in browser | Unconditionally links `tokio`/`reqwest`/`gix`/`keyring`; violates `10 Mbps LCP <= 350 ms` budget (`eval.voxlang.org/v1/eval` is canonical). |
| Adding `candle-core`/`onnxruntime` to CORE L0–L3 (`vox-search`) | Violates `layers.toml` `D-09` and `transport-providers.v1.json` (`no cmake`/`libclang`). |
| Autonomous agent editing of `human_attested_by` | Strictly forbidden by `AGENTS.md` and `documentation-governance.md`. |
| Unapproved edits to `crate-edges.allow.v1.json`, `fan-in-snapshot.v1.json`, `layers.toml`, or `transport-providers.v1.json` | `USER-AUTHORIZED-ONLY`; escalate proposals instead. |
| WASI compilation of `.vox` scripts | Retired by ADR-048 in favor of `--caps` interpreter isolation (`vox-plugin-runtime-wasm` is strictly for MCP skill sandboxing). |

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| `SCAN-01` | Phase 735 | Pending |
| `SCAN-02` | Phase 735 | Pending |
| `SCAN-03` | Phase 735 | Pending |
| `SCAN-04` | Phase 735 | Pending |
| `SCAN-05` | Phase 735 | Pending |
| `SCAN-06` | Phase 735 | Pending |
| `SCAN-07` | Phase 735 | Pending |
| `SCAN-08` | Phase 735 | Pending |
| `SEC-01` | Phase 736 | Pending |
| `SEC-02` | Phase 736 | Pending |
| `SEC-03` | Phase 736 | Pending |
| `SEC-04` | Phase 736 | Pending |
| `SEC-05` | Phase 736 | Pending |
| `SEC-06` | Phase 736 | Pending |
| `SEC-07` | Phase 736 | Pending |
| `SEC-08` | Phase 736 | Pending |
| `COMP-01` | Phase 737 | Pending |
| `COMP-02` | Phase 737 | Pending |
| `COMP-03` | Phase 737 | Pending |
| `COMP-04` | Phase 737 | Pending |
| `COMP-05` | Phase 737 | Pending |
| `COMP-06` | Phase 737 | Pending |
| `COMP-07` | Phase 737 | Pending |
| `COMP-08` | Phase 737 | Pending |
| `COMP-09` | Phase 737 | Pending |
| `COMP-10` | Phase 737 | Pending |
| `ORCH-01` | Phase 738 | Pending |
| `ORCH-02` | Phase 738 | Pending |
| `ORCH-03` | Phase 738 | Pending |
| `ORCH-04` | Phase 738 | Pending |
| `ORCH-05` | Phase 738 | Pending |
| `ORCH-06` | Phase 738 | Pending |
| `ORCH-07` | Phase 738 | Pending |
| `ORCH-08` | Phase 738 | Pending |
| `ORCH-09` | Phase 738 | Pending |
| `ORCH-10` | Phase 738 | Pending |
| `MENS-01` | Phase 739 | Pending |
| `MENS-02` | Phase 739 | Pending |
| `MENS-03` | Phase 739 | Pending |
| `MENS-04` | Phase 739 | Pending |
| `MENS-05` | Phase 739 | Pending |
| `MENS-06` | Phase 739 | Pending |
| `MENS-07` | Phase 739 | Pending |
| `MENS-08` | Phase 739 | Pending |
| `DATA-01` | Phase 740 | Pending |
| `DATA-02` | Phase 740 | Pending |
| `DATA-03` | Phase 740 | Pending |
| `DATA-04` | Phase 740 | Pending |
| `DATA-05` | Phase 740 | Pending |
| `DATA-06` | Phase 740 | Pending |
| `DATA-07` | Phase 740 | Pending |
| `DATA-08` | Phase 740 | Pending |
| `DATA-09` | Phase 740 | Pending |
| `GUI-01` | Phase 741 | Pending |
| `GUI-02` | Phase 741 | Pending |
| `GUI-03` | Phase 741 | Pending |
| `GUI-04` | Phase 741 | Pending |
| `GUI-05` | Phase 741 | Pending |
| `GUI-06` | Phase 741 | Pending |
| `GUI-07` | Phase 741 | Pending |
| `GUI-08` | Phase 741 | Pending |
| `CLI-01` | Phase 742 | Pending |
| `CLI-02` | Phase 742 | Pending |
| `CLI-03` | Phase 742 | Pending |
| `CLI-04` | Phase 742 | Pending |
| `CLI-05` | Phase 742 | Pending |
| `CLI-06` | Phase 742 | Pending |
| `CLI-07` | Phase 742 | Pending |
| `CLI-08` | Phase 742 | Pending |
| `DOCS-01` | Phase 743 | Pending |
| `DOCS-02` | Phase 743 | Pending |
| `DOCS-03` | Phase 743 | Pending |
| `DOCS-04` | Phase 743 | Pending |
| `DOCS-05` | Phase 743 | Pending |
| `DOCS-06` | Phase 743 | Pending |
| `DOCS-07` | Phase 743 | Pending |
| `DDD-01` | Phase 744 | Pending |
| `DDD-02` | Phase 744 | Pending |
| `DDD-03` | Phase 744 | Pending |
| `DDD-04` | Phase 744 | Pending |
| `DDD-05` | Phase 744 | Pending |

**Coverage:**
- v1 requirements: 81 total
- Mapped to phases: 81
- Unmapped: 0 ✓

---
*Requirements defined: 2026-12-29 (after 8-domain forensic audit + 2-cycle DDD reconciliation)*
