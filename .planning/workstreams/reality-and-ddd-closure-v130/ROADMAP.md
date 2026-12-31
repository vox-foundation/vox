# Roadmap: Full-Repository Reality Audit, Anti-Laziness Gate Closure & End-to-End Feature Build-Out (`v13.0`)

**Milestone:** `v13.0`  
**Workstream:** `reality-and-ddd-closure-v130` (`VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=reality-and-ddd-closure-v130`)  
**Phase Numbering:** Continuing cleanly after `v12.9` (`Phases 730–734`) → `Phases 735–744`  
**Forensic Audit Source:** [`docs/src/architecture/repo-wide-reality-and-ai-laziness-audit-2026.md`](../../../docs/src/architecture/repo-wide-reality-and-ai-laziness-audit-2026.md)  
**DDD Reconciliation:** [`DOUBT-RECONCILIATION.md`](DOUBT-RECONCILIATION.md) (`Cycle 1` single-model + `Cycle 2` OpenAI Codex CLI `gpt-6-luna`)

## Dependency DAG & Wave Topology

| Phase | Stage | Mode | Depends On | Primary Disjoint Ownership | Requirements |
|---|---|---|---|---|---|
| **735** | Stage 1: Scanners & Shrink-Only CI Ratchet | `[SEQUENTIAL]` | Pinned base SHA worktree | `vox-code-audit`, `vox-audit`, `vox-drift-check`, `vox-rule-pack`, `vox-cli-ci`, `.github/workflows/`, `scripts/quality/`, `honestyScan.ts` | `SCAN-01..08` |
| **736** | Stage 2: Security, Hermetic Vaults, Crypto & HITL | `[SEQUENTIAL]` | Phase 735 | `vox-secrets`, `vox-crypto`, `vox-identity`, `vox-oauth-pkce`, `vox-skills/src/sandbox`, `vox-container`, `vox-plugin-speech`, `NeedsYouSurface.tsx`, banned crypto callers | `SEC-01..08` |
| **737** | Stage 3: Compiler, Codegen, Runtime & Constrained Gen | `[PARALLEL-SAFE]` with 739/743 (disjoint crates) | Phase 736 | `vox-ast`, `vox-compiler`, `vox-codegen*`, `vox-rn-codegen`, `vox-deploy-codegen`, `vox-grammar-export`, `vox-constrained-gen`, `vox-lsp`, `vox-langtool`, `vox-actor-runtime`, `vox-workflow-runtime`, `examples/golden/` | `COMP-01..10` |
| **738** | Stage 4: Orchestrator, Single-Funnel LLM & Live `jj`/Pity/MCP | `[SEQUENTIAL]` | Phase 736, 737 (for `vox_actor_runtime` boundary) | `vox-orchestrator*`, `vox-llm-egress`, `vox-openai`, `vox-openclaw-runtime`, `vox-git`, `vox-vcs`, `vox-forge`, `contracts/operations/` | `ORCH-01..10` |
| **739** | Stage 5: MENS ML, Real Eval, Serving, Oratio STT & Plugins | `[PARALLEL-SAFE]` with 737 (after 736) | Phase 736 | `vox-populi`, `vox-ml-cli`, `vox-corpus`, `vox-eval`, `vox-quantize`, `vox-speech`, `vox-tauri-stt`, `vox-plugin-*`, `patches/` | `MENS-01..08` |
| **740** | Stage 6: DB Sync, Embeddings, Scientia & Gamify | `[SEQUENTIAL]` | Phase 736, 738 (for `llm_embed` & `vox-gamify::ai`) | `vox-db*`, `vox-search`, `vox-graph-reader`, `vox-scientia`, `vox-research-shim`, `vox-publisher`, `vox-gamify` | `DATA-01..09` |
| **741** | Stage 7: Axis Desktop/Remote GUI, Stateful VUV & E2E | `[SEQUENTIAL]` | Phase 738, 739, 740 | `crates/vox-gui/**`, `clients/runtime-*`, `apps/**`, `contracts/gui/command-backends.v1.yaml` | `GUI-01..08` |
| **742** | Stage 8: Scriptorium Terminal, CLI & `voxup` | `[PARALLEL-SAFE]` with 741 (after 738/739) | Phase 736, 738, 739 | `vox-term`, `vox-terminal-core`, `vox-cli`, `vox-cli-share`, `vox-cli-research`, `vox-package`, `vox-project-scaffold`, `vox-telemetry-otlp`, `voxup`, `scripts/install.*`, `Dockerfile*` | `CLI-01..08` |
| **743** | Stage 9: Docs Pipeline, Live `<VoxPlayground />` & L10n | `[PARALLEL-SAFE]` with 741/742 (disjoint) | Phase 735 (after doc/CLI names freeze in 742 for `DOCS-07`) | `vox-doc-pipeline`, `vox-doc-inventory`, `docs-astro/`, `docs/src/`, `docs/i18n/`, `README.md` | `DOCS-01..07` |
| **744** | Stage 10: DDD Re-Audit, Mutation Proofs & Closure | `[SEQUENTIAL]` | Phases 735–743 | Cross-repo verification, ratchet flip to `0`, `repo-wide-reality-and-ai-laziness-audit-2026.md` | `DDD-01..05` |

## External-Service Stop Conditions (`BLOCKED_EXTERNAL`)

No phase may claim green by mocking or faking an unavailable external host or credential. When an external proof target is unreachable, record `BLOCKED_EXTERNAL` with the exact missing secret/host and keep the code path fail-closed:
- `eval.voxlang.org/v1/eval` (`DOCS-04`), Zenodo / OpenReview / arXiv deposit endpoints (`DATA-06`), RunPod / Vast.ai live pods (`SEC-06`), NVIDIA CUDA / Windows hardware (`MENS-03`, `MENS-06`), `vox-ops` signed leaderboard feed (`DOCS-05`), and human reviewer attestations for `golden-drift-eval-set.v2.json` (`DOCS-01`).

---

## Phase Details

### Phase 735 (Stage 1): Deep Anti-Laziness Scanners & Shrink-Only CI Ratchet

**Goal:** Make Vox's static/CI enforcement layer impossible to bypass silently, isolate the milestone worktree cleanly, and deploy a collision-resistant shrink-only ratchet blocking all *new* deficits immediately without bricking existing CI.  
**Requirements:** `SCAN-01..08`  
**Worktree Rule:** Provision a clean isolated worktree from a pinned committed SHA (`VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=reality-and-ddd-closure-v130`) — never wait on or touch dirty WIP files in the primary checkout.  
**Doubt Hypotheses:**
- `ToestubRunMode::EnforceWarn` silently passed every `Error`/`Warning` because 0 rules emit `Critical`.
- Re-keying ratchets on `(file, symbol_name, rule_id)` collides across nested scopes/overloads and lets dead entries mask regressions.
- Adding `vox-gui` Rust builds into `ci.yml`'s `ui` job blows the 30-min cap unless isolated in a dedicated `gui-rust` job.  
**Success Criteria:**
1. Ratchet rejects (a) new findings, (b) stale entries whose finding was fixed, and (c) net growth without `--epoch-note`; `toestub` scans all workspace `crates/` plus `.vox`/`.svelte`/multi-line TS.
2. Zero-production-caller reachability loads all `kind = "binary"` roots from `layers.toml` (including `vox-langtool`, `vox-cargo-shim`) plus plugin/Tauri/MCP/codegen allowlists.
3. Live `vox-arch-check` runs cleanly in CI (after resolving exact current findings — not blindly trusting `v122`'s stale report), and `ci.yml` includes the dedicated Linux `gui-rust` job (`libasound2-dev`, `ui/dist`, sidecar stubs, `VOX_GUI_SKIP_SIDECAR_AUTOBUILD=1`).
4. `vox-rule-pack` fails on zero-fixture rules; `cr-l8-corpus-feedback.yml`, `test-health.mjs`, `audit-workspace-health.vox`, and `audit-telemetry.vox` fail closed; `vox-cli` (not `vox-cli-review`) owns LLM code-review execution; `Pollinations.ai` egress and dead stubs are removed cleanly with synced baselines.

### Phase 736 (Stage 2): Security, Hermetic Vaults, Crypto & HITL Integrity

**Goal:** Eliminate real keychain/config pollution from tests, harden crypto/key-zeroization/OAuth/sandboxing, close every direct banned-crypto and secret-env violation without violating `L0` or `36/36` fan-in, and remove fabricated HITL approval diffs.  
**Requirements:** `SEC-01..08`  
**Success Criteria:**
1. Running `vox-secrets`, `vox-cli`, and `vox-integration-tests` writes zero entries to the real OS Keychain, real `VOX_HOME`, or Windows `%APPDATA%\vox\remote-consent`.
2. `SymKey` redacts `Debug` + zeroizes on drop; `v2` BLAKE3-KDF X25519 `seal`/`open` round-trips and decrypts legacy `v1` payloads; `vox secrets sync --mesh` + `unseal` round-trips with registered X25519 keys.
3. Zero direct `sha2`/`sha3`/`blake3` imports remain outside `vox-crypto` (never using `vox-foundation` for hashing; any unavoidable new `-> vox-crypto` edge is halted for explicit owner approval of `crate-edges.allow.v1.json`).
4. OAuth missing-`state` fails closed; `SandboxedSkillRunner` keeps seccomp enabled, avoids pipe deadlock, and kills timed-out children; `PodmanRuntime::run` applies resource limits; `NeedsYouSurface.tsx` renders zero fake git diffs; `vox-plugin-speech` has zero `unsafe { set_var }`.

### Phase 737 (Stage 3): Compiler, Codegen, Runtime & Constrained Decoding

**Goal:** Make Vox's core language paradigms (`actor`, `spawn`, `broadcast`, `@scheduled`, `workflow`, `@webhook`, `@auth`, `@live`, `@cache`, `@ai`, `--interp`, constrained decoding, LSP) genuinely work end-to-end across compiled app mode and interpreter mode.  
**Requirements:** `COMP-01..10`  
**Success Criteria:**
1. Un-ignored app-mode (`vox_codegen::codegen_rust::generate`) compile+execute tests prove live `actor` messaging, `Supervisor` sibling abort, sync+async `@scheduled` cron execution, compiled `activity` dispatch, HMAC-verified `@webhook`, claim-verified `@auth`, mounted SSE/WS/`@live` (strictly inside `http.rs`), and `@cache` TTL/tag invalidation.
2. `--interp` executes `const`, `state_machine`, `url`, `forall`, `@ai`, and higher-order builtins (`[1,2,3].map(str)`); transitive effect-based workflow determinism catches bare and helper non-determinism.
3. `vox-grammar-export` and `tree-sitter-vox` match Vox 0.7 bare keywords; `vox-constrained-gen` passes multi-token nested block/expression decoding tests; `vox-lsp` provides HIR hover/goto-def/`did_close`/UTF-16 positions.
4. All 5 plain-`fn` actor/webhook/workflow goldens are rewritten with real constructs + `@test`s; dead `gc.rs`, idle-game builtins, 5 unlinked `.rs` files, `rolldown_adapter.rs`, and `vox-codegen-ts/src/schema/` are retired.

### Phase 738 (Stage 4): Orchestrator, Single-Funnel LLM Egress & Live `jj`/Pity/MCP

**Goal:** Enable real `populi-transport`/`jj`/`token-counting` in shipping daemons, wire the `v12.4` coordination suite into live dispatch, unify every LLM caller onto `vox_actor_runtime::llm` / `vox-llm-egress`, and replace stubbed MCP/VCS/Forge/OpenClaw handlers.  
**Requirements:** `ORCH-01..10`  
**Success Criteria:**
1. Boot-profile tests verify `vox-orchestrator-d` and `vox-gui` enable `populi-transport`, `token-counting`, and `jj` (zero `*_noop.rs` linking).
2. Real TCP `orch.tool_call` tests prove `PityDispatcher`, `ProjectCoordinator`, `CrossRepoChangeStack`, `SingleFlightDedupBus`, `CrossTabIntentRegistry`, `ConflictResolutionTask`, and pooled `JjActorHandle` drive live orchestrator state.
3. Zero raw-`reqwest` LLM vendor stacks remain outside `vox-llm-egress`; SSE multi-byte UTF-8 splitting, Gemini thought-only `MAX_TOKENS`, Anthropic `cache_control`, and `VoxLocal` `:11435` pass targeted unit+wiremock tests.
4. `ToolReceiptLedger` persists `succeeded`/`task_id`/`tool_name`; `vox_call_mcp_lazy`, `vox_file_diff_and_diagnostics`, `vox_gsd_execute_phase`, `POST /concilium/action`, `gix` `vox-git` (`packed-refs` + `feat/foo`), `wiremock`-verified `vox-forge` (`PUT /merge`, `merged_at`), and `ArsRuntime` execute cleanly; legacy stubs are retired with atomic `operations-sync --write`.

### Phase 739 (Stage 5): MENS ML, Real Eval, Serving, Oratio STT & Plugins

**Goal:** Eliminate fake evaluation/loss/checkpoint fabrication, fix plugin ABI UB and packaging gaps, wire real vLLM/MLX/quantize/Sherpa/Metal-Whisper/desktop-STT paths, and keep L3→L4 plugin boundaries clean via dynamic `vox-plugin-host` loading.  
**Requirements:** `MENS-01..08`  
**Success Criteria:**
1. `MlBackend` passes concurrent handle tests without raw-pointer aliasing/double-free; `vox-plugin-host` rejects missing/mismatched `artifacts-sha3`; `"oratio" <-> "vox-plugin-speech"` and `--path` `target/release` installs work; all `Plugin.toml` files match `0.7.0`.
2. `vox mens eval-gate --five-spokes` runs real `eval-spoke` inference (synthetic 19/25 string-overwriting, `ln()` decay, and 128-byte dummy `adapter.safetensors` fabricator deleted); `vox-eval` checks Vox 0.7 + `vox-jsonschema-util`.
3. `VllmLoraClient` uses real `/v1/load_lora_adapter`; `vox mens export-mlx` converts real transposed Candle/PEFT tensors; `vox-quantize` emits `tokenizer*.json`; Sherpa `.int8.onnx` resolves on `vox-ml-cli` (`vox-cli` stays `49/50` deps); `vox-plugin-speech` target-gates `metal` on macOS only.
4. `vox-plugin-nvml-probe` and `vox-plugin-runtime-wasm` load dynamically via `vox-plugin-host` (zero compile-time L3/L5→L4 deps); 5 active `patches/*` stay intact while 2 unused dirs and `harness_before_after.rs` are removed.

### Phase 740 (Stage 6): DB Sync, Out-of-Core Neural Embeddings, Honest Scientia & Gamify

**Goal:** Make `VoxDb` remote sync and concurrency safe, replace fake FNV-1a neural masquerades with real out-of-core embeddings, stop scholarly DOI/ORCID forgery and RAG self-poisoning, and un-brick Ludus DBs with real crypto verification.  
**Requirements:** `DATA-01..09`  
**Success Criteria:**
1. `DbConfig::Remote` / `EmbeddedReplica` calls `db.push().await` on write-through/shutdown; `INSERT ... RETURNING id` replaces 19+ `last_insert_rowid()` races; `VoxDbPool` asserts file-backed local WAL only.
2. `vox-actor-runtime/src/llm/embed.rs` deletes FNV-1a `"gte-modernbert-base"` seeding and routes real dense embeddings out-of-core via `llm_embed` (honest `lexical_bm25_only` offline); BEIR integration test enforces `contracts/kb/retrieval-baseline.v1.json`.
3. `run_research` verifies post-synthesis `answer` claims and spans; `ExternalEmissionGate::verify` enforces SHA3-256 (`vox_crypto::compliance_hash`) on real scholarly staging; `findings_site` sanitizes HTML; `chronofact`, `PreregistrationV1`, Crossref XML, `syndicate`, and sandboxed `run_replay` pass real tests; fake DOIs/Carberry ORCID/fake `HackerNews` `Success` are gone.
4. Existing DBs with `schema_version 1000..=1020` open and migrate cleanly without `LegacySchemaChain`; `VerifiedLeaderboardSnapshotV1` verifies real Ed25519+BLAKE3 via `vox-crypto`; battle/quest verification uses `ToestubEngine` via MCP/CLI boundary; shop upgrades persist.

### Phase 741 (Stage 7): Vox Axis Desktop/Remote GUI, Stateful VUV & Real-Backend Playwright E2E

**Goal:** Unblock Remote Axis (`vox serve`) across all daemon surfaces, eliminate every synthetic fallback/mock dataset from production Axis views, deliver real stateful `.vox` VUV v2 surfaces, repair standalone apps/clients, and run Playwright against a real spawned Rust backend.  
**Requirements:** `GUI-01..08`  
**Success Criteria:**
1. `manifest::tests::every_daemon_module_has_a_routing_decision` passes; all 16 previously locked-out daemon surfaces open cleanly in Remote Axis with per-button host degradation and forwarded `permission_mode`.
2. `honestyScan.ts` + Vitest pass with zero synthetic fallback datasets/curves across all 11 audited Axis surfaces; 3 `vox_src/*.vox` views manage real state/queries/body UI.
3. `real-backend-journeys.spec.ts` passes against a real spawned `vox serve` / `vox-orchestrator-d` binary (Consuming prebuilt `linux` artifacts in CI; fake `realBackendServer.ts` retired).
4. `clients/runtime-web`, `clients/runtime-rn`, `apps/editor/vox-vscode`, `apps/vox-mental-tracker`, and `apps/marquee/{chat,todo-auth}` build and pass runtime tests; `apps/experimental/visualizer` (+ `nightly.yml:1568`) and `apps/interop/marquee_app` are retired cleanly.

### Phase 742 (Stage 8): Scriptorium Terminal, CLI Surfaces & `voxup` Distribution

**Goal:** Make `vox-term` and every advertised `vox` CLI / `voxup` / container surface behave honestly and reliably end-to-end across macOS, Linux, and Windows.  
**Requirements:** `CLI-01..08`  
**Success Criteria:**
1. `vox-terminal-core` `?prompt`/`/ai`/`/ask` routes through `vox-orchestrator` (zero new L3 edge), `/clear`/`/compact`/`/model`/`/budget` mutate real `Session` state, and `vox-term` resets `VtGrid` per block with scrollback, async PTY submit, and `[shell]` default.
2. `"VOX_INFERENCE_PROFILE"` replaces `"vox_populi::inference_PROFILE"`; `vox share` untars macOS `.tgz`, sets `Set-Cookie`, uses 256-bit constant-time tokens, and passes real tests; `vox doctor --json`, `vox plan status`, `vox repair`, `vox init`/`play`, and redacted `vox telemetry enqueue` pass targeted tests.
3. `install.{sh,ps1}` + `voxup` (`install`/`rollback`/`update`/`--ml`) preserve active metadata, stamp `artifacts-sha3`, and re-link `PATH` binaries atomically without half-installed states.
4. `Dockerfile`, `Dockerfile.populi`, `populi-entrypoint.vox`, and `docker-compose.yml` (`:3921`) build/lint cleanly; `vox sync` handles git deps; dead `vox openclaw serve`, `vox ars share`, and `docker-telemetry.yml` are retired.

### Phase 743 (Stage 9): Docs Pipeline Truth, Live `<VoxPlayground />` & 7-Locale L10n

**Goal:** Make Vox's self-healing doc pipeline, `voxlang.org` interactive islands, `/download/` honesty, and 7-locale `docs/i18n/` experience accurate and live-verified.  
**Requirements:** `DOCS-01..07`  
**Success Criteria:**
1. `LlmVerifyCache::get()` rejects self-citing entries; `extractor.rs`/`resolver.rs` catch `<id>` CLI prefixes, `--flags`, snake_case `vox_*` MCP tools, `impl` items, `docs-astro/src/data/*.ts`, and `docs/i18n/**`; `--refresh-freshness-ledger` tracks live `HEAD` and `DocState::Drifting`; `vox audit docs --review-golden` supports human-only attestation (`bot-metrics.v1.json` reset to `0`).
2. `<VoxPlayground />` calls `POST https://eval.voxlang.org/v1/eval` (or reports `BLOCKED_EXTERNAL` honestly while preserving captured fallback notice) and honors `Astro.props.initialCode` across all 24 English + i18n tutorial pages.
3. `<VoxLeaderboardArena />` runs real WebCrypto Ed25519 verification + working window filters; `/download/` clearly gates pre-1.0 source-only state; Mermaid renders locally (zero `cdn.jsdelivr.net` requests); `trust-signals.spec.ts` passes in CI.
4. `docs/i18n/<locale>/**` preserves `/<locale>/` prefixes on internal links, localizes frontpage island chrome, passes doc lint/doctests, and verifies fallback banners in `l10n-locales.spec.ts`; flagship docs match `0.7.0` and live CLI/MCP counts.

### Phase 744 (Stage 10): DDD Full-Repo Re-Audit, Mutation Proofs & Zero-Ratchet Closure

**Goal:** Prove every upgraded gate actually catches regressions, burn every ratchet to `0`, confirm full-stack live E2E + hosted CI greenness, complete cross-model DDD + `/gsd-code-review --fix` + STRIDE sign-off, and regenerate the canonical audit report from live gate outputs.  
**Requirements:** `DDD-01..05`  
**Success Criteria:**
1. Mutation matrix executes against every Phase 735 scanner/gate across Rust, TS, TSX, Svelte, and Vox covering duplicate scoped symbols, unsupported syntax, renamed files, missing graph roots, expired/unreasoned suppressions, stale-baseline reintroduction, multi-line hollow bodies, and zero-fixture rules — all failing closed (`exit 1`).
2. All shrink-only ratchets reach `0` and global `EnforceStrict` is enabled in PR/Nightly CI.
3. Hosted CI shards + live smoke proofs pass (with any unavailable external host explicitly logged `BLOCKED_EXTERNAL`, never mocked green).
4. Cross-model Codex DDD reconciliation, `/gsd-code-review --fix`, and STRIDE security audit close with `threats_open: 0`, and `docs/src/architecture/repo-wide-reality-and-ai-laziness-audit-2026.md` is refreshed from live outputs.
