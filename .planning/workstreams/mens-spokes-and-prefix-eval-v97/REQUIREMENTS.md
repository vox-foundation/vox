# Requirements: Milestone `v9.7` (`mens-spokes-and-prefix-eval-v97`)

**Defined:** 2026-11-30
**Core Value:** Accelerate MENS evaluation across hybrid Gated-DeltaNet + full-attention models with bit-exact shared-prefix state caching and full timing/funnel telemetry, then train, behaviorally gate, and non-destructively publish `rust` and `harness`/tool QLoRA spokes backed by paired before/after evidence.

## v1 Requirements

### 1. Hybrid Prefix-KV + DeltaNet Eval Cache & Telemetry (`CACHE`)

- [x] **CACHE-01**: `vox-plugin-mens-candle-metal` and `vox-plugin-mens-candle-cuda` replace unconditional `model.empty_cache()` in `generate()` with snapshot-restored shared-prefix caching across both full-attention `FullKvCache` (narrowed contiguous `[0..prefix_len]` slices copied into fresh per-request decode buffers) and `qwen3_5_text` `LinearStateCache` (`conv_state` + `recurrent_state`), snapping `prefix_len = (lcp_len.min(prompt_len - 1) / 64) * 64` to `DELTANET_CHUNK_SIZE = 64` and lifting the `seq_len > 1 && cache_len > 0` refusal via rectangular `causal_mask_with_offset(q_len, kv_len)`.
- [x] **CACHE-02**: Automated greedy sameness tests verify token-identical completions between cold `pos = 0` full prefill and prefix-cached suffix decode on both dense `qwen3` and hybrid `qwen3_5_text`, while preserving `item_checkpoint.rs` cache-key JSON (`checkpoint_inputs`, `reasoning_inputs`, `ADAPTER_SERVING`) and `mens/config/eval-gates-ladder.yaml` (`policy_blake3`) byte-for-byte.
- [x] **CACHE-03**: `generate_from_json` (`ML_BACKEND_REVISION = 4`, additive `#[serde(default)]` fields) returns `completion_tokens`, `prefill_ms`, `decode_ms`, `total_ms`, `prefill_tok_s`, `decode_tok_s`, `stop_reason`, and `kv_prefix_cache_hit_tokens`, and `eval-local`, `eval-reasoning*`, and `eval-spoke` reports segregate `cached_items` from `generated_items` and record measured cold-vs-warm wall-time speedup.
- [x] **CACHE-04**: `eval-local` emits a mutually exclusive 7-stage failure funnel (`parse`, `typecheck`, `anti_stub`, `signature`, `runtime_panic`, `assertion_failed`, `truncated`) summing to `n`, and `eval-reasoning-compare --sequential` supports fast `3×32` Look 1..4 collateral screening for inner-loop iterations while keeping full `3×128` required for release gates.

### 2. Truthful 3-Axis Stamping, XML/JSON Tool Parity & Live Spoke Gate Engine (`SPOKE`)

- [x] **SPOKE-01**: Both `TrainingManifest` structs (`vox-populi` + `vox-plugin-mens-candle-core`), `train-record.json`, and `adapter_card.json` stamp `backend`, `spoke`, `spokes`, `data_slice_histogram`, `verification_histogram`, `truncated_rows`, and `prompt_trimmed_rows` (`#[serde(default)]`), retiring `hub-cards.yaml`'s `default_spoke: vox-lang` fallback and duplicate `mix-agents.yaml` while marking non-QLoRA profiles (`rocks`, `research`, `populi-meta`, `research-expert`) as `retrieval_only`.
- [x] **SPOKE-02**: `vox-eval::episode`, `vox-orchestrator-mcp` salvage, and `eval_local.rs` unify JSON envelopes and `<tool_call><function=NAME><parameter=K>V</parameter></function></tool_call>` XML—slicing `answer_region` (post-`</think>`) before extraction, applying JSON-Schema-guided scalar coercion on unquoted XML values, and expanding `salvage-cases.v1.jsonl` to `>= 20` cases.
- [x] **SPOKE-03**: `vox-ml-cli mens eval-spoke` executes live checkpointed `MlBackend` inference (with prefix-KV caching and `<|im_start|>user\n<tool_response>...` multi-turn ChatML formatting) across the `72`-episode `agent_episodes` suite and an expanded `>= 40`-item offline `std`-only `rust_bench` suite (`rustc --edition 2024`, `<think>` + ```` ```rust ```` fence stripping, registered in `HeldoutFirewall`).
- [x] **SPOKE-04**: `eval-gate` (`run_gate.rs` & `check_run.rs`) generalizes across all trained spokes, flips `eval-gates-rust.yaml` and `eval-gates-agents.yaml` to `block: true, require_report: true`, enforces fail-closed 7-suite decontamination (`6` existing suites + `rust_bench` + `agent_episodes`), and populates `spoke_gates.json` (`vox_mens_spoke_gates_v1`) from real base-vs-adapter receipts.

### 3. Curated `rust` & `harness`/Tool Spoke Corpora & Base Baselines (`DATA`)

- [x] **DATA-01**: `vox-ml-cli mens corpus build-rust-v97` curates `train_mixed_rust.jsonl` (`25,440` raw rows -> `3,500–5,500` verified rows) via `syn::parse_file` checks, orphan-`&self` / out-of-context filtering, `rust_bench` forbidden-token alignment, `16×4` MinHash + FPS clone capping, `<= 1,850`-token tail guard, `vox_rust_review` exclusion, ~15–20% reasoning replay, and 7-suite decontamination (`contracts/reports/mens-rust-corpus-v97-provenance.json`).
- [x] **DATA-02**: `vox-ml-cli mens corpus build-harness-v97` harvests and curates `2,000–3,500` secret-redacted, schema-validated workspace tool, GSD workflow, and error-recovery trajectories for both mono `mix-harness.yaml` and decomposed `mix-tool-selection.yaml` + `mix-argument-generation.yaml`, verified zero-leakage against `episodes.v1.jsonl` (`contracts/reports/mens-harness-corpus-v97-provenance.json`).
- [x] **DATA-03**: Clean-checkout CI tests (`mix_prepare.rs` and spoke config tests) verify `mix-rust.yaml`, `mix-harness.yaml`, `mix-tool-selection.yaml`, and `mix-argument-generation.yaml` (`optional: false` fail-closed at mix runtime while clean-checkout safe when `.gitignore`d `mens/data/*.jsonl` artifacts are absent), with zero absolute local paths in committed `*.mix_report.json` files.
- [x] **DATA-04**: Serial 1-GPU Metal baseline runs score unadapted `Qwen3.5-4B`, `Qwen3.5-9B`, `FrogNano-4B-2609`, and `MiMo-V2.6-Distill-Qwen-9B` across `agent_episodes` (`72`), `rust_bench` (`>= 40`), and `3×128` `<think>` collateral slices using Phase `570`'s prefix-cached engine (`contracts/reports/mens-v97-spoke-baselines.json`).

### 4. `harness` Mono vs. Decomposed Bake-Off, Challengers & Embedder (`HARN`)

- [x] **HARN-01**: Train mono `harness` vs. decomposed `tool-selection` + `argument-generation` QLoRA adapters (`W-BFD W=64`, `seq_len=2048`, `--lora-exclude-lm-head` on tied `4B`) sequentially (`1` Metal GPU job at a time) on `Qwen3.5-4B`, scoring both head-to-head on live `72`-episode `agent_episodes` (`tool_selection_acc`, `arg_schema_valid`, `format_compliance`, `error_recovery`) + `3×128` McNemar collateral (`alpha = 0.05`).
- [x] **HARN-02**: Train and evaluate `Qwen3.5-9B` plus challenger bases (`microsoft/FrogNano-4B-2609` Apache-2.0 and `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` MIT + attribution) under the winning `4B` topology (`mono` or `decomposed`), recording paired episode deltas, latency, and peak Metal memory in `contracts/reports/mens-v97-harness-bakeoff.json`.
- [x] **HARN-03**: Retire the losing harness topology from active `domain-profiles.yaml` training targets and update `domain-profiles.yaml` + `domain_router.rs` agentic base pointers strictly to bases that passed `eval-gates-agents.yaml` and McNemar collateral.
- [x] **HARN-04**: Wire `Qwen/Qwen3-Embedding-0.6B` (`hub.embedder` via `vox mens serve` `/v1/embeddings` -> `vox_actor_runtime::llm::llm_embed`, zero `candle-*` edge in `vox-search`) and verify top-$k$ tool/skill retrieval recall on `agent_episodes/tool-catalog.v1.json`.

### 5. `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate (`RUST`)

- [x] **RUST-01**: Train `rust` QLoRA spoke on `Qwen3.5-4B` (`W-BFD W=64`, `seq_len=2048`, `--lora-exclude-lm-head`) over the curated `v97` Rust corpus (`1` Metal GPU job), stamping full 3-axis `TrainingManifest` histograms, wall-clock duration, and peak Metal memory.
- [x] **RUST-02**: Train `rust` QLoRA spoke on `Qwen3.5-9B` (`W-BFD W=64`, `seq_len=2048`, untied `lm_head` LoRA) sequentially after `4B` completes and clears its gate check.
- [x] **RUST-03**: Score both `4B` and `9B` `rust` adapters against their Phase `572` unadapted bases on the `>= 40`-item `rust_bench` (`rustc --edition 2024` compile + unit-test pass@1 + `anti_stub` + zero forbidden-API escapes) and `3×128` `<think>` McNemar collateral (`alpha = 0.05`), writing `gate_receipt.rust.json` and updating `spoke_gates.json`.
- [x] **RUST-04**: Update `domain-profiles.yaml` (`rust` profile base pointer off legacy `Qwen3-8B` `strong_code_default` onto gate-passed `Qwen3.5-4B`/`9B`) and publish paired Before/After metrics in `contracts/reports/mens-v97-rust-spoke-summary.json`.

### 6. Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure (`SYNC`)

- [x] **SYNC-01**: Repair `hub_sync.rs` (`stage_publish_bundle_spoke` & `pull`) so non-`vox-lang` spokes stage exclusively under `spokes/<spoke>/` (`candle_qlora_adapter.safetensors`, `peft/`, `adapter_manifest.json`, `train-record.json`, `gate_receipt.<spoke>.json`, `spoke_gates.json`, `suite_report.*.json`, `distribute_merged = false`, `spoke-<sp>-v<N>` tags) without clobbering root `vox-lang` weights/`README.md`/`v<N>` tags, and support specialist challenger slugs (`vox-mens-mimo-v2.6-9b`, `vox-mens-frognano-4b`) + automatic MIT `NOTICE.md` attribution when `attribution_required == true`.
- [x] **SYNC-02**: Push all gate-passed `rust` and `harness`/tool spoke adapters + curated spoke datasets (`vox-mens-data-rust`, `vox-mens-data-harness`) to Hugging Face (`brbrainerd/*`), upgrade `vox-mens-index` (`sizes[]` + `spokes[]` matrix preserving `vox-mens-playground`) and the HF Collection, and pass `lints_hold_on_rendered_cards_dir` with `0` errors.
- [x] **SYNC-03**: Update `docs/src/reference/mens-models.md`, `docs/src/reference/mens-training-data-contract.md`, `docs/src/architecture/mens-v97-spokes-and-prefix-eval-research-2026.md`, and federated satellite READMEs (`voxlang.org`, `vox-axis`), passing `vox-doc-pipeline --lint-only`, `vox audit docs --check-drift`, and `vox ci cross-repo-parity`.
- [x] **SYNC-04**: Complete `/gsd-code-review --fix`, write `contracts/reports/mens-v97-flywheel-summary.json`, verify `vox-ml-cli mens hub sync --namespace brbrainerd` reports `100%` `in_sync` & `passed` across all hub rungs and trained spokes, and merge to `main` with green CI and live `voxlang.org` confirmation.

## v2 Requirements (Deferred)

- **GRANITE-01**: Native ~200-LoC Candle `ibm-granite/granite-4.2-8b` GQA port + `aLoRA` intrinsic multi-spoke switching over a shared base KV cache.
- **WEBGPU-08B**: Merged-ONNX `0.8B` in-browser WebGPU execution inside `vox-mens-playground`.
- **VOXLANG-2B4B-V7**: Refresh `2B` (`v3`) and `4B` (`v2`) `vox-lang` rungs from `dogfood_v6` onto `dogfood_v7 (v2)` + `seq_len=2048` W-BFD.

## Out of Scope

| Feature | Reason |
|---------|--------|
| New Cargo crate dependencies or `crate-edges.allow.v1.json` exceptions | Locked workspace crates (`candle-*`, `syn`, `vox-eval`, `vox-jsonschema-util`, `xxhash-rust`) cover 100% of `v9.7` scope. |
| Duplicating 18–50 GB merged base weights per spoke on Hugging Face | Spokes publish lightweight `30–280 MB` LoRA + PEFT + gate receipts under `spokes/<spoke>/` (or specialist challenger repos with `distribute_merged = false`). |
| Mutating `ItemCheckpoint` hash inputs or lowering `eval-gates-ladder.yaml` thresholds | Preserves cached baseline validity and cryptographic gate integrity (`policy_blake3`). |
| Concurrent Metal GPU jobs | Strictly `1` GPU process at a time on Apple Silicon unified memory. |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| `CACHE-01..04` | Phase 570 | Complete |
| `SPOKE-01..04` | Phase 571 | Complete |
| `DATA-01..04` | Phase 572 | Complete |
| `HARN-01..04` | Phase 573 | Complete |
| `RUST-01..04` | Phase 574 | Complete |
| `SYNC-01..04` | Phase 575 | Complete |

**Coverage:**
- v1 requirements: 24 total
- Mapped to phases: 24
- Unmapped: 0 ✓

---
*Requirements defined: 2026-11-30*
*Last updated: 2026-11-30 after 4-agent v9.7 technical research*
