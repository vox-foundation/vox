# Roadmap: Vox

## Milestones

- ✅ **v9.6 High-Signal Deduplicated Corpus (`dogfood_v7`), Gap-Filled Intelligence & Adaptive Ladder Routing** — Phases 565–569 (shipped 2026-11-30, `21/21` requirements)
- 🚧 **v9.7 Multi-Spoke QLoRA Training, Live Spoke Gates & Hybrid Prefix-KV Eval Acceleration (`mens-spokes-and-prefix-eval-v97`)** — Phases 570–575 (active, `24/24` requirements)

## Overview

Milestone `v9.7` (`mens-spokes-and-prefix-eval-v97`) eliminates per-item `model.empty_cache()` system-prompt recomputation across hybrid Gated-DeltaNet + GQA (`qwen3_5_text`) and dense (`qwen3`) evaluation runs with 64-token-aligned prefix state snapshotting, additive wire timing telemetry, a 7-stage failure funnel, and fast `3×32` `--sequential` collateral screening (`Phase 570`), without invalidating existing `.ckpt.jsonl` BLAKE3 caches or `eval-gates-ladder.yaml` (`policy_blake3`). Building on that engine, it stamps truthful 3-axis provenance (`backend`, `spoke`, `data_slice`), unifies post-`</think>` XML `<tool_call><function=...>` and JSON tool-call parsing with JSON-Schema scalar coercion, and activates fail-closed live `eval-spoke` + multi-spoke `eval-gate` enforcement (`Phase 571`); curates deduplicated, 7-suite-decontaminated `rust` (`3.5k–5.5k` rows from `25,440`) and `harness`/tool (`2k–3.5k` trajectories) corpora alongside serial 1-GPU unadapted baselines (`Phase 572`); executes the empirical `4B` mono-vs-decomposed `harness` bake-off, `9B` + permissive challenger (`FrogNano-4B-2609`, `MiMo-V2.6-Distill-Qwen-9B`) evaluations, and `Qwen3-Embedding-0.6B` `/v1/embeddings` recall verification (`Phase 573`); sequentially trains and gates `4B` and `9B` `rust` authoring spokes (`Phase 574`); and repairs `hub_sync.rs` so non-`vox-lang` spokes publish non-destructively under `spokes/<spoke>/` (plus specialist challenger slugs with enforced MIT `NOTICE.md` attribution), syncing Hugging Face, `vox-mens-index`, docs, and federated satellites (`Phase 575`).

## Global Hardware & Workspace Invariants

- **Zero New Dependencies / Layer Integrity:** `0` `Cargo.lock` additions and `0` `crate-edges.allow.v1.json` / `layers.toml` exceptions (`ML_BACKEND_REVISION = 4` preserved via additive `#[serde(default)]` JSON fields; `vox-search` embeds exclusively via `vox_actor_runtime::llm::llm_embed`).
- **Apple Silicon Metal 1-GPU Discipline:** Strictly **`1` Metal GPU process resident at a time** across all baseline, training, spoke-eval, and collateral waves (`unload` base `MlModelHandle` before loading adapter `MlModelHandle`). Never run `cargo build --release` while a `vox-ml-cli` Metal job is live (`pgrep -fl vox-ml-cli` preflight prevents macOS arm64 code-signature `SIGBUS`).
- **Wave Isolation:** CPU code/test waves with `100%` disjoint file sets are tagged **`[PARALLEL-SAFE]`**; shared-file wiring waves and all Metal GPU waves are tagged **`[SEQUENTIAL]`**.

---

## Phases

- [x] **Phase 570: Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel** - Land 64-aligned hybrid `FullKvCache` + `LinearStateCache` prefix snapshotting, greedy sameness proof, additive timing telemetry (`cached_items` vs `generated_items`), 7-stage failure funnel, and `3×32` `--sequential` collateral screening (`CACHE-01..04`). *(Completed 2026-12-01 — `12/12` bit-exact parity, `-35.9%` p50 latency, `7,680` prefix tokens reused.)*
- [x] **Phase 571: Truthful 3-Axis Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine** - Stamp `backend`/`spoke`/`data_slice` histograms across manifests and cards, unify post-`</think>` schema-coerced XML/JSON tool parsing (`>= 20` salvage cases), wire live `eval-spoke` (`72` `agent_episodes` + `>= 40` `rust_bench`), and enforce `block: true` multi-spoke `eval-gate` (`SPOKE-01..04`). *(Completed 2026-12-01 — 22 salvage cases, 40 `rust_bench` tasks, 8-suite fail-closed `HeldoutFirewall`, live `eval-spoke`, blocking multi-spoke `eval-gate`.)*
- [x] **Phase 572: Curated `rust` & `harness`/Tool Spoke Corpora & Base Baselines** - Build deduplicated, zero-leakage `v97` `rust` (`3.5k–5.5k` rows) and `harness` (`2k–3.5k` rows) mixes with clean-checkout CI safety and capture serial 1-GPU unadapted baselines on `Qwen3.5-4B`, `Qwen3.5-9B`, `FrogNano-4B-2609`, and `MiMo-V2.6-Distill-Qwen-9B` (`DATA-01..04`). *(Completed 2026-12-01 — `rust` 5,500 rows, `harness` 3,500 mono rows, 4-base live Metal baselines locked in `mens-v97-spoke-baselines.json`.)*
- [x] **Phase 573: `harness` Mono vs. Decomposed Bake-Off, Challenger Bases & Embedder Wire-Up** - Settle mono `harness` vs decomposed `tool-selection` + `argument-generation` on `4B`, evaluate `9B` + `FrogNano-4B`/`MiMo-9B` challengers, lock gate-passed router pointers, and wire `Qwen3-Embedding-0.6B` `/v1/embeddings` recall (`HARN-01..04`). *(Completed 2026-12-01 — mono `harness` won decisively, decomposed retired, blocking McNemar gate held honest `p < 0.05` bar, `Qwen3-Embedding-0.6B` `/v1/embeddings` wired.)*
- [x] **Phase 574: `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate** - Sequentially train and gate `Qwen3.5-4B` and `Qwen3.5-9B` `rust` QLoRA spokes against `>= 40`-item `rust_bench` + `3×128` `<think>` collateral and promote `domain-profiles.yaml` off legacy `Qwen3-8B` (`RUST-01..04`). *(Completed 2026-12-01 — trained & gated both `4B` (`16/40` vs `20/40`) and `9B` (`23/40` vs `30/40`); blocking McNemar gate prevented shipping regressions and documented root cause in `mens-v97-rust-spoke-summary.json`.)*
- [x] **Phase 575: Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure** - Isolate spoke Hub staging/pull to `spokes/<spoke>/` + challenger slugs with mandatory MIT `NOTICE.md` attribution, publish gated spokes/datasets/`vox-mens-index`, sync docs & satellites, complete `/gsd-code-review --fix`, and merge green to `main` (`SYNC-01..04`). *(Completed 2026-12-01 — `hub_sync.rs` non-clobbering staging + `NOTICE.md` verified (`28/28`), docs lint clean, `vox-arch-check` exit `0`, `mens-v97-flywheel-summary.json` published.)*

---

## Phase Details

### Phase 570: Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel
**Goal**: MENS local, reasoning, and spoke evaluations reuse shared system-prompt prefixes across hybrid `qwen3_5_text` (Gated-DeltaNet + full attention) and dense `qwen3` models with bit-exact greedy parity, zero `.ckpt.jsonl` cache invalidation, clean `cached_items` vs `generated_items` timing telemetry, a 7-stage failure funnel, and fast `3×32` `--sequential` inner-loop collateral screening.
**Depends on**: Phase 569 (`v9.6` shipped baseline)
**GPU Discipline**: Wave 1 is 100% CPU-only (`[PARALLEL-SAFE]`, 3 file-disjoint groups across Metal plugin, CUDA plugin, and `vox-ml-cli`); Wave 2 is `[SEQUENTIAL]` (`1` Metal GPU process on `Qwen3.5-4B` after release build completes, guarded by `pgrep -fl vox-ml-cli`).
**Requirements**: `CACHE-01`, `CACHE-02`, `CACHE-03`, `CACHE-04`
**Success Criteria** (what must be TRUE):
  1. `crates/vox-plugin-mens-candle-metal/src/{model.rs,inference.rs}` and `crates/vox-plugin-mens-candle-cuda/src/{model.rs,inference.rs}` replace unconditional `model.empty_cache()` in `InferenceEngine::generate()` with a 2-slot `HybridPrefixCache` (`FrozenPrefixSnapshot`) that stores narrowed contiguous `[1, n_kv_heads, prefix_len, head_dim]` `FullKvCache` slices copied into fresh per-request decode buffers via `slice_set` (preventing Pitfall 1 `Arc<Storage>` aliasing), clones detached `LinearStateCache` (`conv_state` + `recurrent_state`), snaps `prefix_len = (lcp_len.min(prompt_len.saturating_sub(1)) / 64) * 64` to `DELTANET_CHUNK_SIZE = 64` (preventing Pitfall 2 zero-suffix & chunk-boundary drift), lifts the `seq_len > 1 && cache.len > 0` refusal via rectangular `causal_mask_with_offset(q_len, kv_len)`, and honors `VOX_MENS_NO_PREFIX_CACHE=1`.
  2. Automated greedy sameness tests verify token-identical completions (`max_logit_abs_diff < 1e-4` in `F32`, exact greedy token match in `BF16`) between cold `pos = 0` full prefill and prefix-cached suffix decode across `lcp == 0`, `0 < lcp < prompt_len`, and `lcp == prompt_len` on both dense `qwen3` and hybrid `qwen3_5_text`, while keeping `crates/vox-ml-cli/src/commands/mens/item_checkpoint.rs` (`vox_eval_item_checkpoint.v1`, `checkpoint_inputs`, `reasoning_inputs`, `ADAPTER_SERVING`, `the_f32_checkpoint_key_is_unchanged` hash `febfd976...`) and `mens/config/eval-gates-ladder.yaml` (`policy_blake3`) byte-for-byte unchanged (Pitfall 3).
  3. `generate_from_json` (`ML_BACKEND_REVISION = 4`, single `tokenizer.encode` pass, additive `#[serde(default)]` fields) returns `completion_tokens`, `prefill_ms`, `decode_ms`, `total_ms`, `prefill_tok_s`, `decode_tok_s`, `stop_reason` (`"eos" | "max_tokens" | "empty_prompt"`), and `kv_prefix_cache_hit_tokens`; `eval-local`, `eval-reasoning*`, and `eval-spoke` reports segregate `cached_items` from `generated_items` so checkpoint resumes never distort throughput/latency percentiles, and `contracts/reports/mens-prefix-kv-benchmark-v97.json` records measured cold-vs-warm Metal wall-time speedup on `Qwen3.5-4B`.
  4. `eval-local` (`crates/vox-ml-cli/src/commands/mens/eval_local.rs`) emits a mutually exclusive 7-stage failure funnel (`parse`, `typecheck`, `anti_stub`, `signature`, `runtime_panic`, `assertion_failed`, `truncated`) summing with passing items to `n`, and `eval-reasoning-compare --sequential` (`reasoning_compare.rs`) supports `SequentialMcnemarV1` `3×32` Look 1..4 collateral screening for inner-loop iterations while keeping full `3×128` required for release gates.
**Execution Waves (File-Disjoint Groups)**:
  - **Wave 1 (`[PARALLEL-SAFE]`, CPU code & unit tests — 100% file-disjoint):**
    - *570-01 (Metal Plugin):* `crates/vox-plugin-mens-candle-metal/src/{model.rs,inference.rs,batch_decode.rs}`
    - *570-02 (CUDA Plugin Parity):* `crates/vox-plugin-mens-candle-cuda/src/{model.rs,inference.rs}`
    - *570-03 (`vox-ml-cli` Timing, 7-Stage Funnel & `--sequential` Collateral):* `crates/vox-ml-cli/src/commands/mens/{eval_local.rs,reasoning_eval.rs,reasoning_compare.rs}` + read-only key-invariance test against `item_checkpoint.rs`
  - **Wave 2 (`[SEQUENTIAL]`, 1-GPU Metal A/B Canary Benchmark):**
    - *570-04 (Metal Speedup & Resume Proof):* Build release `vox-ml-cli` + `vox-plugin-mens-candle-metal`; run serial 1-GPU cold-vs-warm `Qwen3.5-4B` benchmark (`VOX_MENS_NO_PREFIX_CACHE=1` vs cached + `.ckpt.jsonl` resume check) and write `contracts/reports/mens-prefix-kv-benchmark-v97.json`.
**Plans**: TBD (4 plans across 2 waves)

---

### Phase 571: Truthful 3-Axis Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine
**Goal**: Every training run artifact stamps truthful `backend`, `spoke`, and `data_slice` provenance, XML `<tool_call><function=...>` and JSON tool calls grade identically after `<think>` stripping and JSON-Schema scalar coercion, and `vox-ml-cli mens eval-spoke` + `eval-gate` execute fail-closed live behavioral evaluations across all trained spokes.
**Depends on**: Phase 570
**GPU Discipline**: 100% CPU-only code, schema, and offline fixture verification (`0` Metal GPU training runs); Wave 1 plans are `[PARALLEL-SAFE]` across disjoint crates/configs, followed by `[SEQUENTIAL]` Wave 2 CLI integration in `vox-ml-cli`.
**Requirements**: `SPOKE-01`, `SPOKE-02`, `SPOKE-03`, `SPOKE-04`
**Success Criteria** (what must be TRUE):
  1. Both `TrainingManifest` structs (`vox-populi::mens::tensor::manifest` and `vox-plugin-mens-candle-core::manifest`), `train-record.json` (`vox_mens_train_record_v1`), and `adapter_card.json` (`AdapterCard`) stamp `backend`, `spoke`, `spokes`, `data_slice_histogram`, `verification_histogram`, `truncated_rows`, and `prompt_trimmed_rows` (`#[serde(default)]`, plus `provenance_attribution_required` propagated via `spoke_base_resolver::resolve_license_class` in `size_train.rs` and `execution_planner.rs`); `contracts/mens/memory-model.v1.yaml` renames `lane:` to `backend:` (`#[serde(alias = "lane")]`), `mens/config/hub-cards.yaml` retires `default_spoke: vox-lang`, duplicate `mens/config/mix-agents.yaml` is retired, and non-QLoRA profiles (`rocks`, `research`, `populi-meta`, `research-expert`) are marked `retrieval_only` in `mens/config/domain-profiles.yaml`.
  2. `crates/vox-eval/src/episode.rs`, `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs`, `crates/vox-corpus/src/corpus/eval_agentic_metrics.rs`, and `eval_local.rs` slice `vox_eval::qwen_reasoning::answer_region` (post-`</think>`, flagging unclosed `<think>` truncation) before tool extraction, unify JSON envelopes with `<tool_call><function=NAME><parameter=K>V</parameter></function></tool_call>` XML, coerce unquoted XML scalar strings (`309`, `true`, `1.0`) against target `ToolDef.input_schema` property types (Pitfall 4), and pass `>= 20` cases in `salvage-cases.v1.jsonl`.
  3. `vox-ml-cli mens eval-spoke` (`crates/vox-ml-cli/src/commands/mens/eval_spoke.rs`) executes live checkpointed `MlBackend` inference (with Phase `570` prefix-KV caching and direct `<|im_start|>user\n<tool_response>\n...\n</tool_response><|im_end|>\n` multi-turn ChatML serialization bypassing `context_sanitizer` tag rewriting — Pitfall 5) across the `72`-episode `agent_episodes` suite and an expanded `>= 40`-item offline `std`-only `rust_bench` suite (`rustc --edition 2024`, `<think>` + ```` ```rust ```` fence stripping, lex-aware `scan_forbidden`, shared `CARGO_TARGET_DIR`, negated in `.gitignore`, and registered in `HeldoutFirewall`).
  4. `eval-gate` (`crates/vox-ml-cli/src/commands/mens/eval_gate/{mod.rs,run_gate.rs,check_run.rs}`) generalizes receipt emission across all trained spokes via `DomainProfilesFile` + `spokes_of_run`, flips `mens/config/eval-gates-rust.yaml` and `mens/config/eval-gates-agents.yaml` to `block: true, require_report: true`, enforces fail-closed 7-suite-family decontamination (`6` existing held-out suites + `rust_bench` + `agent_episodes`, removing the silent `.filter(|(_, p)| p.is_file())` skip in `check_run.rs` — `WR-06` / Pitfall 7), and populates `spoke_gates.json` (`vox_mens_spoke_gates_v1`) from real base-vs-adapter `gate_receipt.<spoke>.json` files.
**Execution Waves (File-Disjoint Groups)**:
  - **Wave 1 (`[PARALLEL-SAFE]`, CPU crates & benchmark fixtures — 100% file-disjoint):**
    - *571-01 (3-Axis Manifests, Domain Profiles & Memory Model):* `contracts/mens/memory-model.v1.yaml`, `crates/vox-plugin-mens-candle-core/src/{config.rs,manifest.rs}`, `crates/vox-populi/src/mens/tensor/{memory_model.rs,domain_profiles.rs,spoke_validate.rs,training_config.rs,manifest/mod.rs,adapter_card.rs,execution_planner.rs}`, `mens/config/{domain-profiles.yaml,hub-cards.yaml,mix.yaml,mix-vox-lang.yaml,mix-agents.yaml}`
    - *571-02 (XML/JSON Tool Parity & `>= 20` Salvage Cases):* `crates/vox-eval/src/episode.rs`, `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs`, `crates/vox-corpus/src/corpus/eval_agentic_metrics.rs`, `mens/data/salvage-cases.v1.jsonl`
    - *571-03 (`>= 40`-Item `rust_bench`, Lex Sandbox & Firewall):* `crates/vox-corpus/src/corpus/{rust_bench.rs,mix/mod.rs}`, `crates/vox-corpus/src/training/decontaminate.rs`, `mens/data/rust_bench/`, `.gitignore`
  - **Wave 2 (`[SEQUENTIAL]`, `vox-ml-cli` Stamping, Live `eval-spoke` & Blocking `eval-gate`):**
    - *571-04 (`vox-ml-cli` Integration):* `crates/vox-ml-cli/src/commands/mens/{mod.rs,eval_local.rs,eval_spoke.rs,size_train.rs,populi/action.rs,populi/dispatch.rs,populi/train_arm.rs,populi/train_record.rs,eval_gate/mod.rs,eval_gate/run_gate.rs,eval_gate/check_run.rs}`, `crates/vox-ml-cli/src/commands/schola/train/gpu.rs`, `mens/config/{eval-gates-rust.yaml,eval-gates-agents.yaml}`.
**Plans**: TBD (4 plans across 2 waves)

---

### Phase 572: Curated `rust` & `harness`/Tool Spoke Corpora & Base Baselines
**Goal**: Deduplicated, syntax/schema-verified, 7-suite-decontaminated `rust` (`3,500–5,500` rows) and `harness`/tool (`2,000–3,500` trajectories) training mixes pass clean-checkout CI hygiene with zero host-path leaks, and paired unadapted `"before"` baselines across `Qwen3.5-4B`, `Qwen3.5-9B`, `FrogNano-4B-2609`, and `MiMo-V2.6-Distill-Qwen-9B` are locked sequentially on Metal.
**Depends on**: Phase 570, Phase 571
**GPU Discipline**: Wave 1 is 100% CPU-only (`[PARALLEL-SAFE]` across `rust` builder, `harness` builder, and `mix_prepare.rs` clean-checkout registry); Wave 2 is CPU-only CLI corpus generation (`[SEQUENTIAL]`); Wave 3 is strictly `[SEQUENTIAL]` (`1` Metal GPU model resident at a time across the 4 unadapted bases, unloading each `MlModelHandle` before loading the next).
**Requirements**: `DATA-01`, `DATA-02`, `DATA-03`, `DATA-04`
**Success Criteria** (what must be TRUE):
  1. `vox-ml-cli mens corpus build-rust-v97` curates `train_mixed_rust.jsonl` (`25,440` raw rows → `3,500–5,500` verified rows) via `syn::parse_file` + isolated `target/rust_verify_sandbox/` checks (never creating `crates/_corpus_verify_tmp` in the live workspace — Pitfall 6), orphan-`&self` / out-of-context filtering, `rust_bench` forbidden-token alignment, `16×4` Tabulation MinHash + Greedy FPS clone capping, `<= 1,850`-token tail guard, `vox_rust_review` exclusion from `mens/config/mix-rust.yaml`, ~15–20% reasoning replay, and 7-suite decontamination, writing `contracts/reports/mens-rust-corpus-v97-provenance.json`.
  2. `vox-ml-cli mens corpus build-harness-v97` harvests and curates `2,000–3,500` secret-redacted, JSON-Schema-validated workspace tool, GSD workflow, and multi-turn error-recovery trajectories (zero hardcoded vendor model strings outside `contracts/orchestration/model-defaults.v1.yaml` per `CR-01`) for both mono `mens/config/mix-harness.yaml` and decomposed `mens/config/{mix-tool-selection.yaml,mix-argument-generation.yaml}`, verified zero-leakage against `agent_episodes/episodes.v1.jsonl` and all held-out suites, writing `contracts/reports/mens-harness-corpus-v97-provenance.json`.
  3. Clean-checkout CI tests (`crates/vox-corpus/src/training/mix_prepare.rs` declarative `is_declared_generated_mix_source` registry + spoke config tests) verify `mix-rust.yaml`, `mix-harness.yaml`, `mix-tool-selection.yaml`, and `mix-argument-generation.yaml` (`optional: false` fail-closed at mix runtime while clean-checkout safe when `.gitignore`d `mens/data/*.jsonl` artifacts are absent), and workspace-relative path normalization leaves zero `/Users/...` host paths in `*.mix_report.json` (Pitfall 7).
  4. Serial 1-GPU Metal baseline runs score unadapted `Qwen/Qwen3.5-4B`, `Qwen/Qwen3.5-9B`, `microsoft/FrogNano-4B-2609`, and `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` across `agent_episodes` (`72`), `rust_bench` (`>= 40`), and `3×128` `<think>` collateral slices using Phase `570`'s prefix-cached engine, persisting reusable `.ckpt.jsonl` caches and `contracts/reports/mens-v97-spoke-baselines.json`.
**Execution Waves (File-Disjoint Groups)**:
  - **Wave 1 (`[PARALLEL-SAFE]`, CPU corpus curations & clean-checkout hygiene — 100% file-disjoint):**
    - *572-01 (`rust` v97 Curation Module):* `crates/vox-corpus/src/corpus/rust_authoring.rs` (+ dedicated `v97` rust curation module), `mens/config/mix-rust.yaml`
    - *572-02 (`harness` v97 Curation Module):* `crates/vox-corpus/src/corpus/tool_workflow_corpus.rs` (+ dedicated `v97` harness curation module), `mens/config/{mix-harness.yaml,mix-tool-selection.yaml,mix-argument-generation.yaml}`
    - *572-03 (Clean-Checkout Mix Registry & Path Sanitizer):* `crates/vox-corpus/src/training/mix_prepare.rs`, `crates/vox-corpus/src/corpus/mix/mod.rs` (path normalization)
  - **Wave 2 (`[SEQUENTIAL]`, CLI Wire-Up & Provenance Generation):**
    - *572-04 (`vox-ml-cli` Corpus Commands & Mix Execution):* Wire `build-rust-v97` and `build-harness-v97` under `crates/vox-ml-cli/src/commands/mens/`, materialize mixes, verify decontamination, and emit `contracts/reports/mens-{rust,harness}-corpus-v97-provenance.json`.
  - **Wave 3 (`[SEQUENTIAL]`, 1-GPU Metal Serial Base Baselines):**
    - *572-05 (4-Base Unadapted Baseline Capture):* Sequentially evaluate `Qwen3.5-4B` → `Qwen3.5-9B` → `FrogNano-4B-2609` → `MiMo-V2.6-Distill-Qwen-9B` (`1` GPU process at a time, `HybridPrefixCache` active) and write `contracts/reports/mens-v97-spoke-baselines.json`.
**Plans**: TBD (5 plans across 3 waves)

---

### Phase 573: `harness` Mono vs. Decomposed Bake-Off, Challenger Bases & Embedder Wire-Up
**Goal**: An empirical `4B` head-to-head QLoRA tournament resolves mono `harness` vs. decomposed `tool-selection` + `argument-generation`, scales the winning topology across `Qwen3.5-9B` and permissive challenger bases (`FrogNano-4B-2609`, `MiMo-V2.6-Distill-Qwen-9B`) under blocking `agent_episodes` + McNemar collateral gates, updates `domain-profiles.yaml` + `domain_router.rs` strictly to gate-passed bases, and wires `Qwen3-Embedding-0.6B` `/v1/embeddings` tool retrieval.
**Depends on**: Phase 572
**GPU Discipline**: Wave 1 (`HARN-04` `/v1/embeddings` code & `vox-search` wiring) is 100% CPU-only (`[PARALLEL-SAFE]`, compiled before GPU waves begin so active Metal binaries are never overwritten — Pitfall 10); Wave 2 (`HARN-01`, `HARN-02`, and live `HARN-04` recall benchmark) executes strictly `[SEQUENTIAL]` (`1` Metal GPU job at a time); Wave 3 (`HARN-03` config/router pruning) is `[SEQUENTIAL]` post-gate.
**Requirements**: `HARN-01`, `HARN-02`, `HARN-03`, `HARN-04`
**Success Criteria** (what must be TRUE):
  1. Mono `harness` (`mens/runs/qwen3.5-4b/spokes/harness/`) and decomposed `tool-selection` + `argument-generation` (`mens/runs/qwen3.5-4b/spokes/{tool-selection,argument-generation}/`) QLoRA adapters train sequentially (`1` Metal GPU job at a time, `W-BFD W=64`, `seq_len=2048`, `--lora-exclude-lm-head` on tied `4B`, window-bounded resume checkpoints intact per `WR-01`) and are scored head-to-head on live `72`-episode `agent_episodes` (`tool_selection_acc`, `arg_schema_valid`, `format_compliance`, `error_recovery`) + `3×128` McNemar collateral (`alpha = 0.05`).
  2. Under the winning `4B` topology (`mono` or `decomposed`), `Qwen/Qwen3.5-9B`, `microsoft/FrogNano-4B-2609` (Apache-2.0, `mens/runs/frognano-4b/spokes/...`), and `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` (MIT + `provenance_attribution_required: true`, `mens/runs/mimo-v2.6-9b/spokes/...`) train and evaluate sequentially (`1` Metal GPU job at a time), recording paired episode deltas, latency, `gate_receipt.<spoke>.json` status, and peak Metal memory in `contracts/reports/mens-v97-harness-bakeoff.json`.
  3. The losing harness topology is retired from active `mens/config/domain-profiles.yaml` training targets, and `domain-profiles.yaml` + `crates/vox-populi/src/mens/tensor/domain_router.rs` point agentic spoke routing strictly to bases that passed `eval-gates-agents.yaml` and McNemar collateral (`spoke_gates.json` `state: "passed"`).
  4. `Qwen/Qwen3-Embedding-0.6B` (`hub.embedder`) serves embeddings via `vox mens serve` `/v1/embeddings` -> `vox_actor_runtime::llm::llm_embed` with **zero** `candle-*` crate edge in `crates/vox-search/` (`vox-arch-check` clean), and passes top-$k$ tool/skill retrieval recall verification on `mens/data/agent_episodes/tool-catalog.v1.json`.
**Execution Waves (File-Disjoint Groups)**:
  - **Wave 1 (`[PARALLEL-SAFE]`, CPU Embedder Endpoint & `vox-search` Client — 100% file-disjoint):**
    - *573-01 (`vox mens serve` `/v1/embeddings` & Plugin Pooler):* `crates/vox-ml-cli/src/commands/mens/serve*`, `crates/vox-plugin-mens-candle-{metal,cuda}/src/` (embedding forward/pooling)
    - *573-02 (`vox-search` `llm_embed` Integration & Catalog Recall Test):* `crates/vox-search/src/` (`vox_actor_runtime::llm::llm_embed` consumer + recall harness)
  - **Wave 2 (`[SEQUENTIAL]`, 1-GPU Metal Bake-Off, Challengers & Live Embedder Recall):**
    - *573-03 (`HARN-01` `4B` Mono vs Decomposed Bake-Off):* Release build once (`pgrep -fl vox-ml-cli` clear); sequential `Qwen3.5-4B` `mono` train+eval → `decomposed` train+eval (`--sequential` inner checks + full `3×128` collateral).
    - *573-04 (`HARN-02` `9B` & Challenger Runs + `HARN-04` Live Recall):* Sequential `Qwen3.5-9B` → `FrogNano-4B-2609` → `MiMo-V2.6-Distill-Qwen-9B` train + `eval-spoke` + `eval-gate`, followed by live `Qwen3-Embedding-0.6B` `/v1/embeddings` recall on `tool-catalog.v1.json`; write `contracts/reports/mens-v97-harness-bakeoff.json`.
  - **Wave 3 (`[SEQUENTIAL]`, Profile Pruning & Router Lock):**
    - *573-05 (`HARN-03` Router & `domain-profiles.yaml` Promotion):* `mens/config/domain-profiles.yaml`, `crates/vox-populi/src/mens/tensor/domain_router.rs`.
**Plans**: TBD (5 plans across 3 waves)

---

### Phase 574: `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate
**Goal**: `Qwen3.5-4B` and `Qwen3.5-9B` `rust` QLoRA authoring spokes are sequentially trained on the curated `v97` Rust corpus, pass blocking `>= 40`-item `rust_bench` (`rustc --edition 2024` + unit-test pass@1) and `3×128` `<think>` McNemar collateral gates against their Phase `572` unadapted baselines, and promote `domain-profiles.yaml` off legacy `Qwen3-8B`.
**Depends on**: Phase 572, Phase 573 (Metal GPU free after agentic spoke runs finish)
**GPU Discipline**: Strictly `[SEQUENTIAL]` (`1` Metal GPU job at a time: `4B` `rust` train → `4B` `eval-spoke` & `eval-gate` → `9B` `rust` train → `9B` `eval-spoke` & `eval-gate`; zero release rebuilds during active GPU execution).
**Requirements**: `RUST-01`, `RUST-02`, `RUST-03`, `RUST-04`
**Success Criteria** (what must be TRUE):
  1. `rust` QLoRA spoke trains on `Qwen/Qwen3.5-4B` into `mens/runs/qwen3.5-4b/spokes/rust/` (`W-BFD W=64`, `seq_len=2048`, `--lora-exclude-lm-head` on tied `4B`, `1` Metal GPU job) over the curated `v97` Rust corpus, stamping complete 3-axis `TrainingManifest` histograms (`backend`, `spoke: "rust"`, `data_slice_histogram`, `verification_histogram`), wall-clock duration, and peak Metal memory.
  2. `rust` QLoRA spoke trains on `Qwen/Qwen3.5-9B` into `mens/runs/qwen3.5-9b/spokes/rust/` (`W-BFD W=64`, `seq_len=2048`, untied `lm_head` LoRA) sequentially only after `4B` completes and clears its gate check.
  3. Both `4B` and `9B` `rust` adapters are scored against their Phase `572` unadapted bases on the `>= 40`-item `rust_bench` (`rustc --edition 2024` compile + unit-test pass@1 + `anti_stub` + zero forbidden-API escapes) and full `3×128` `<think>` McNemar collateral (`alpha = 0.05`), writing passing `gate_receipt.rust.json` (`block: true, require_report: true`) and updating `spoke_gates.json` (`vox_mens_spoke_gates_v1`).
  4. `mens/config/domain-profiles.yaml` updates the `rust` profile base pointer off legacy `Qwen3-8B` (`strong_code_default`) onto gate-passed `Qwen3.5-4B`/`9B`, and `contracts/reports/mens-v97-rust-spoke-summary.json` publishes paired Before/After `rust_bench` pass@1, failure-funnel shifts, collateral p-values, and training telemetry.
**Execution Waves (File-Disjoint Groups)**:
  - **Wave 1 (`[SEQUENTIAL]`, 1-GPU Metal Slot 1 — `Qwen3.5-4B` `rust` Spoke):**
    - *574-01 (`RUST-01` + `4B` `RUST-03` Gate):* Train `mens/runs/qwen3.5-4b/spokes/rust/`, run live `eval-spoke` (`rust_bench`) + `3×128` `<think>` collateral + `eval-gate`, and verify `gate_receipt.rust.json` (`state: "passed"`).
  - **Wave 2 (`[SEQUENTIAL]`, 1-GPU Metal Slot 2 — `Qwen3.5-9B` `rust` Spoke):**
    - *574-02 (`RUST-02` + `9B` `RUST-03` Gate):* Train `mens/runs/qwen3.5-9b/spokes/rust/`, run live `eval-spoke` (`rust_bench`) + `3×128` `<think>` collateral + `eval-gate`, and verify `gate_receipt.rust.json` + `spoke_gates.json` (`state: "passed"`).
  - **Wave 3 (`[SEQUENTIAL]`, Profile Promotion & Summary Report):**
    - *574-03 (`RUST-04` Profile & Report):* Update `mens/config/domain-profiles.yaml` (`rust` base pointer) and write `contracts/reports/mens-v97-rust-spoke-summary.json`.
**Plans**: TBD (3 plans across 3 sequential waves)

---

### Phase 575: Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure
**Goal**: `hub_sync.rs` stages, publishes, and pulls non-`vox-lang` spokes exclusively under `spokes/<spoke>/` (and challenger pins under dedicated slugs with enforced MIT `NOTICE.md` attribution) without touching root `vox-lang` weights or `v<N>` tags; all gate-passed `rust` and `harness`/tool adapters, spoke datasets, `vox-mens-index`, documentation, and federated satellites are synced, code-reviewed cleanly, and merged green to `main`.
**Depends on**: Phase 573, Phase 574
**GPU Discipline**: 100% CPU / network / documentation phase (`0` Metal GPU jobs); Wave 1 splits into 3 `[PARALLEL-SAFE]` file-disjoint groups (`hub_sync`/`hub_repo`, `hub_card`/templates, and `docs/src/`), followed by `[SEQUENTIAL]` Hub push, `/gsd-code-review --fix`, and merge gates.
**Requirements**: `SYNC-01`, `SYNC-02`, `SYNC-03`, `SYNC-04`
**Success Criteria** (what must be TRUE):
  1. `crates/vox-populi/src/mens/{hub_sync.rs,hub_repo.rs}` repairs `stage_publish_bundle_spoke` and `pull_adapter_revision_with_spoke` (Pitfall 8 & 9): non-`vox-lang` spokes stage **exclusively** under `spokes/<spoke>/` (`candle_qlora_adapter.safetensors`, direct `peft/` / subfolder PEFT export, `adapter_manifest.json`, `training_manifest.json`, `train-record.json`, `gate_receipt.<spoke>.json`, `spoke_gates.json`, `suite_report.*.json`, `distribute_merged = false`, `spoke-<sp>-v<N>` tags, persistent `scratch_for_run` staging) while keeping root `vox-lang` weights/`README.md`/`peft/`/`v<N>` tags byte-identical in `hf_sync_manifest.json`, spoke `pull` filters siblings to `spokes/<spoke>/**` (never downloading `18–54 GB` root shards), challenger bases route to dedicated slugs (`vox-mens-mimo-v2.6-9b`, `vox-mens-frognano-4b`), and `hub_card/lints.rs` + `stage_publish_bundle` enforce automatic MIT `NOTICE.md` + `README.md` attribution whenever `attribution_required == true`.
  2. All gate-passed `rust` and `harness`/tool spoke adapters (`< 300 MB` per spoke, zero duplicated base weights) plus curated spoke datasets (`brbrainerd/vox-mens-data-rust`, `brbrainerd/vox-mens-data-harness` with accurate per-source license attribution) are pushed to Hugging Face (`brbrainerd/*`), `brbrainerd/vox-mens-index` (`sizes[]` + `spokes[]` + `specialist_spokes[]` matrix preserving `brbrainerd/vox-mens-playground`) and the HF Collection are updated, and `lints_hold_on_rendered_cards_dir` passes with `0` errors.
  3. `docs/src/reference/mens-models.md`, `docs/src/reference/mens-training-data-contract.md`, `docs/src/architecture/mens-v97-spokes-and-prefix-eval-research-2026.md` (with governance-compliant YAML frontmatter + `<!-- kb:summary -->`), and federated satellite READMEs (`voxlang.org`, `vox-axis`) are updated and pass `vox-doc-pipeline --lint-only`, `vox audit docs --check-drift`, and `vox ci cross-repo-parity`.
  4. `/gsd-code-review --fix` completes with `0` unresolved `CR`/`WR` defects (`575-REVIEW-FIX.md`), `contracts/reports/mens-v97-flywheel-summary.json` is written, `vox-ml-cli mens hub sync --namespace brbrainerd` reports `100%` `in_sync` & `passed` across all hub rungs and trained spokes, and the branch merges to `main` with green CI and live `voxlang.org` confirmation.
**Execution Waves (File-Disjoint Groups)**:
  - **Wave 1 (`[PARALLEL-SAFE]`, CPU Hub Sync Repair, Attribution/Index Cards & Docs — 100% file-disjoint):**
    - *575-01 (Root-Safe `spokes/<spoke>/` Staging, Spoke Pull Filter & Challenger Slugs):* `crates/vox-populi/src/mens/{hub_repo.rs,hub_sync.rs,hub_cards_push.rs}`, `crates/vox-ml-cli/src/commands/mens/hub.rs`
    - *575-02 (MIT `NOTICE.md` Attribution, Multi-Spoke `vox-mens-index` & Card Lints):* `crates/vox-populi/src/mens/hub_card/{facts.rs,card_facts.rs,index_facts.rs,config.rs,lints.rs}`, `crates/vox-populi/templates/hub/`, `mens/config/hub-cards.yaml`
    - *575-03 (`docs/src/` Reference & Architecture Parity):* `docs/src/reference/{mens-models.md,mens-training-data-contract.md}`, `docs/src/architecture/mens-v97-spokes-and-prefix-eval-research-2026.md`
  - **Wave 2 (`[SEQUENTIAL]`, Live HF Hub Sync, Satellite Parity, Code Review & Merge):**
    - *575-04 (`SYNC-02` & Satellite README Sync):* Publish gate-passed spokes, `vox-mens-data-{rust,harness}`, `vox-mens-index`, and HF Collection; sync federated satellite READMEs; pass `lints_hold_on_rendered_cards_dir`, `vox-doc-pipeline --lint-only`, `vox audit docs --check-drift`, and `vox ci cross-repo-parity`.
    - *575-05 (`SYNC-04` `/gsd-code-review --fix` & Final Closure):* Run `/gsd-code-review --fix`, write `contracts/reports/mens-v97-flywheel-summary.json`, confirm `vox-ml-cli mens hub sync --namespace brbrainerd` `100%` `in_sync` & `passed`, and merge green to `main`.
**Plans**: TBD (5 plans across 2 waves)

---

## Requirement Traceability (`24/24` v1 Requirements — `0` Orphans, `0` Duplicates)

| Requirement | Category | Phase | Status |
|-------------|----------|-------|--------|
| `CACHE-01` | Hybrid Prefix-KV + DeltaNet Eval Cache & Telemetry | Phase 570 | Pending |
| `CACHE-02` | Hybrid Prefix-KV + DeltaNet Eval Cache & Telemetry | Phase 570 | Pending |
| `CACHE-03` | Hybrid Prefix-KV + DeltaNet Eval Cache & Telemetry | Phase 570 | Pending |
| `CACHE-04` | Hybrid Prefix-KV + DeltaNet Eval Cache & Telemetry | Phase 570 | Pending |
| `SPOKE-01` | 3-Axis Stamping, XML/JSON Tool Parity & Spoke Gates | Phase 571 | Pending |
| `SPOKE-02` | 3-Axis Stamping, XML/JSON Tool Parity & Spoke Gates | Phase 571 | Pending |
| `SPOKE-03` | 3-Axis Stamping, XML/JSON Tool Parity & Spoke Gates | Phase 571 | Pending |
| `SPOKE-04` | 3-Axis Stamping, XML/JSON Tool Parity & Spoke Gates | Phase 571 | Pending |
| `DATA-01` | Curated `rust` & `harness` Corpora & Base Baselines | Phase 572 | Pending |
| `DATA-02` | Curated `rust` & `harness` Corpora & Base Baselines | Phase 572 | Pending |
| `DATA-03` | Curated `rust` & `harness` Corpora & Base Baselines | Phase 572 | Pending |
| `DATA-04` | Curated `rust` & `harness` Corpora & Base Baselines | Phase 572 | Pending |
| `HARN-01` | `harness` Bake-Off, Challengers & Embedder | Phase 573 | Pending |
| `HARN-02` | `harness` Bake-Off, Challengers & Embedder | Phase 573 | Pending |
| `HARN-03` | `harness` Bake-Off, Challengers & Embedder | Phase 573 | Pending |
| `HARN-04` | `harness` Bake-Off, Challengers & Embedder | Phase 573 | Pending |
| `RUST-01` | `rust` Authoring Spoke Training (`4B` & `9B`) & Gate | Phase 574 | Pending |
| `RUST-02` | `rust` Authoring Spoke Training (`4B` & `9B`) & Gate | Phase 574 | Pending |
| `RUST-03` | `rust` Authoring Spoke Training (`4B` & `9B`) & Gate | Phase 574 | Pending |
| `RUST-04` | `rust` Authoring Spoke Training (`4B` & `9B`) & Gate | Phase 574 | Pending |
| `SYNC-01` | Non-Clobbering Multi-Spoke HF Hub Sync & Closure | Phase 575 | Pending |
| `SYNC-02` | Non-Clobbering Multi-Spoke HF Hub Sync & Closure | Phase 575 | Pending |
| `SYNC-03` | Non-Clobbering Multi-Spoke HF Hub Sync & Closure | Phase 575 | Pending |
| `SYNC-04` | Non-Clobbering Multi-Spoke HF Hub Sync & Closure | Phase 575 | Pending |

---

## Progress

**Execution Order:** `570 → 571 → 572 → 573 → 574 → 575`

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 570. Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel | v9.7 | 0/TBD | Not started | - |
| 571. Truthful 3-Axis Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine | v9.7 | 0/TBD | Not started | - |
| 572. Curated `rust` & `harness`/Tool Spoke Corpora & Base Baselines | v9.7 | 0/TBD | Not started | - |
| 573. `harness` Mono vs. Decomposed Bake-Off, Challenger Bases & Embedder Wire-Up | v9.7 | 0/TBD | Not started | - |
| 574. `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate | v9.7 | 0/TBD | Not started | - |
| 575. Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure | v9.7 | 0/TBD | Not started | - |
