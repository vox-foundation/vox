# Architecture Research

**Domain:** Native Multi-Spoke QLoRA Training, Live Behavioral Spoke Gates, Hub Adapter Subfolder Publishing & Hybrid GQA+DeltaNet Prefix-KV Eval Acceleration (`v9.7` / `mens-spokes-and-prefix-eval-v97`)
**Researched:** 2026-11-30
**Confidence:** HIGH (verified directly against `vox-populi`, `vox-ml-cli`, `vox-eval`, `vox-corpus`, `vox-plugin-mens-candle-{core,metal,cuda}`, and live `mens/runs/qwen3.8-27b/` artifacts)

## Standard Architecture

### System Overview

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│                   L3 CLI & Gate Orchestration (`crates/vox-ml-cli`)                  │
├──────────────────────────────────────────────────────────────────────────────────────┤
│  ┌─────────────────────┐  ┌──────────────────────┐  ┌─────────────────────────────┐  │
│  │ `mens/populi/`      │  │ `mens/eval_local.rs` │  │ `mens/eval_gate/`           │  │
│  │ `train_arm.rs`      │  │ `reasoning_eval.rs`  │  │ `run_gate.rs` + `eval_spoke`│  │
│  │ `train_record.rs`   │  │ `item_checkpoint.rs` │  │ (`agent_episodes`/`rust`)   │  │
│  └──────────┬──────────┘  └──────────┬───────────┘  └──────────────┬──────────────┘  │
│             │                        │                             │                 │
├─────────────┼────────────────────────┼─────────────────────────────┼─────────────────┤
│             ▼                        ▼ (`MlBackend` ABI JSON)      ▼                 │
│  ┌───────────────────────────────────┐  ┌─────────────────────────────────────────┐  │
│  │ L4 Execution Plugins (`cdylib`)   │  │ L2/L3 Domain & Hub SSOT (`vox-populi`,  │  │
│  │ `vox-plugin-mens-candle-metal`    │  │ `vox-eval`, `vox-corpus`)               │  │
│  │ `vox-plugin-mens-candle-cuda`     │  │  • `tensor/domain_profiles.rs`          │  │
│  │ `vox-plugin-mens-candle-core`     │  │  • `tensor/adapter_card.rs`             │  │
│  │  • `HybridPrefixCache` (64-align) │  │  • `mens/gate_policy.rs`                │  │
│  │  • `prefix_causal_mask`           │  │  • `mens/hub_repo.rs` + `hub_sync.rs`   │  │
│  │  • Timing & `stop_reason` wire    │  │  • `mens/hub_card/` (`vox-mens-index`)  │  │
│  └──────────────────┬────────────────┘  └────────────────────┬────────────────────┘  │
│                     │                                        │                       │
├─────────────────────┴────────────────────────────────────────┴───────────────────────┤
│                         Artifact & Hugging Face Hub Storage                          │
│  ┌───────────────────────────────┐  ┌───────────────────────┐  ┌──────────────────┐  │
│  │ `mens/runs/<slug>/`           │  │ `<ns>/vox-mens-<slug>`│  │ `<ns>/vox-mens-` │  │
│  │ `└── spokes/<spoke>/`         │  │ `├── (merged once)`   │  │ `index` + Space  │  │
│  │   • LoRA + PEFT + receipts    │  │ `└── spokes/<spoke>/` │  │ (multi-spoke     │  │
│  │   • 3-axis stamped JSONs      │  │   • 30–280 MB / spoke │  │  gate grid)      │  │
│  └───────────────────────────────┘  └───────────────────────┘  └──────────────────┘  │
└──────────────────────────────────────────────────────────────────────────────────────┘
```

### Component Responsibilities

| Component | Responsibility | Exact Codebase Seam |
|-----------|----------------|---------------------|
| `InferenceEngine` & `HybridPrefixCache` | Persistent in-memory model handle (`CandleModel::engine: Mutex<InferenceEngine>`), 64-token-aligned GQA KV + Gated-DeltaNet state prefix caching, rectangular prefix causal masking, and per-call prefill/decode timing | `crates/vox-plugin-mens-candle-metal/src/{inference.rs,model.rs,batch_decode.rs}`, `crates/vox-plugin-mens-candle-cuda/src/{inference.rs,model.rs}` |
| `ItemCheckpoint` & Eval Harnesses | Crash-safe append-only `.ckpt.jsonl` cache (`vox_eval_item_checkpoint.v1`), timing percentile & failure-funnel aggregation over uncached vs generated items, and live model inference for `heldout_bench_v2`, `reasoning_eval`, `agent_episodes`, and `rust_bench` | `crates/vox-ml-cli/src/commands/mens/{item_checkpoint.rs,eval_local.rs,reasoning_eval.rs,eval_spoke.rs}` |
| 3-Axis Provenance Stampers | Truthful stamping of `backend`, `spoke`, and `data_slice` (`data_slice_histogram` + `verification_histogram`) across training config, run manifest, train record, and adapter card | `crates/vox-plugin-mens-candle-core/src/{config.rs,manifest.rs}`, `crates/vox-populi/src/mens/tensor/{manifest/mod.rs,adapter_card.rs}`, `crates/vox-ml-cli/src/commands/mens/populi/{train_arm.rs,train_record.rs}` |
| Multi-Spoke Gate Policy & Runner | Evaluates ladder collateral (`gate_receipt.json`) plus every applying domain spoke (`gate_receipt.<spoke>.json`) against `spoke-gate-state.v1.schema.json` (`spoke_gates.json`) | `crates/vox-populi/src/mens/gate_policy.rs`, `crates/vox-ml-cli/src/commands/mens/eval_gate/{mod.rs,run_gate.rs,check_run.rs,policy.rs}` |
| Multi-Spoke Hub Sync & Index | Publishes/pulls `spokes/<spoke>/` LoRA + PEFT + receipts without duplicating 18–54 GB merged base weights, supports pinned specialist bases (`MiMo-9B`, `FrogNano-4B`, `Qwen3Guard-0.6B`), and renders the multi-spoke matrix on `<ns>/vox-mens-index` | `crates/vox-populi/src/mens/{hub_repo.rs,hub_sync.rs,hub_cards_push.rs}`, `crates/vox-populi/src/mens/hub_card/{facts.rs,card_facts.rs,index_facts.rs}` |

---

## Recommended Project Structure

```
mens/
├── config/
│   ├── domain-profiles.yaml          # Spoke SSOT: vox-lang, rust, tool-selection, argument-generation, harness, safety
│   ├── eval-gates-ladder.yaml        # Release collateral policy (fixed_n + sequential_mcnemar_v1 inner-loop schedule)
│   ├── eval-gates.yaml               # vox-lang spoke behavioral gate
│   ├── eval-gates-rust.yaml          # rust spoke gate (block: true, require_report: true once live)
│   ├── eval-gates-agents.yaml        # tool-selection / argument-generation / harness gate (n=72 agent_episodes)
│   ├── hub-cards.yaml                # Per-size & per-spoke prose blurbs (zero hardcoded digits)
│   └── mix-{vox-lang,rust,tool-selection,argument-generation,harness}.yaml
└── runs/
    ├── qwen3.8-27b/                  # Ladder base rung root (`vox-lang` default alias + optional 1x merged CausalLM)
    │   ├── recombined_full/          # Optional ONCE-only merged CausalLM (never copied into spokes/*)
    │   ├── candle_qlora_adapter.safetensors
    │   ├── training_manifest.json    # Stamped: backend, spoke="vox-lang", data_slice_histogram
    │   ├── train-record.json         # Stamped: backend, spoke="vox-lang", non-null truncated_rows
    │   ├── adapter_card.json         # Stamped: backend, spoke="vox-lang", spokes=["vox-lang"], data_slices
    │   ├── spoke_gates.json          # Aggregated rows across ladder + all trained spokes on this base_pin
    │   └── spokes/
    │       ├── vox-lang/             # Hard-linked spoke bundle + PEFT (`adapter_config.json`, `adapter_model.safetensors`)
    │       ├── rust/                 # Standalone QLoRA run dir (`--domain rust --output-dir .../spokes/rust`)
    │       ├── tool-selection/       # Standalone QLoRA run dir (or `harness/` winner from tournament)
    │       └── argument-generation/
    ├── mimo-v2.6-9b/                 # Specialist base (`XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B@1f09ddcc...`)
    │   └── spokes/{tool-selection,argument-generation,harness}/   # Adapter-only (no recombined_full/)
    ├── frognano-4b/                  # Specialist base (`microsoft/FrogNano-4B-2609@1844d060...`)
    │   └── spokes/{harness,tool-selection,argument-generation}/   # Adapter-only
    └── qwen3guard-0.6b/              # Specialist guardrail base (`Qwen/Qwen3Guard-Gen-0.6B@fada3b2f...`)
        └── spokes/safety/            # Adapter-only
```

### Structure Rationale

- **Zero new workspace crates (`layers.toml` untouched):** Every change lands inside existing L1–L4 crates (`vox-eval`, `vox-corpus`, `vox-populi`, `vox-ml-cli`, `vox-plugin-mens-candle-{core,metal,cuda}`). No new crate edges or `Cargo.lock` additions are needed.
- **One Hub repository per `base_pin`, subfolders per `spoke`:** Grouping `spokes/<spoke>/` under `<ns>/vox-mens-<model_slug>` keeps each spoke upload at `30–280 MB` (Candle LoRA + HF PEFT + receipts), avoids duplicating `18–54 GB` merged weights, and works directly with `PeftModel.from_pretrained(repo_id, subfolder="spokes/<spoke>")` and `vllm serve <base_pin> --enable-lora --lora-modules <spoke>=<local_spoke_peft_dir>`.

---

## Architectural Patterns

### Pattern 1: Plugin ↔ `vox-ml-cli` Wire Contract for Hybrid Prefix-KV + DeltaNet Caching & Additive Timing (Zero `.ckpt.jsonl` Invalidation)

**What:** Reuse the existing `MlBackend::run_inference(&MlModelHandle, prompt_json)` JSON wire boundary (`backend.rs:107-126`, which already holds a persistent `Mutex<InferenceEngine>` across a `with_backend` session) to cache shared system/instruction prefixes across items and return detailed prefill/decode telemetry, while keeping outbound `prompt_json` and `.ckpt.jsonl` header inputs **byte-for-byte unchanged**.

**Why naive KV prefix truncation fails on Qwen3.5 / Qwen3.8:**
1. **Batch decode is disabled for hybrid models (`batch_decode.rs:150-152`):** `Qwen3.5-{0.8B,2B,4B,9B}`, `Qwen3.8-27B`, `MiMo-V2.6-Distill-Qwen-9B`, and `FrogNano-4B` all have `uses_linear_attention() == true` (e.g., `48` linear + `16` full layers on `27B`), so 100% of `eval-local` and `eval-reasoning-compare` calls execute sequentially through `InferenceEngine::generate` (`inference.rs:917`), which currently calls `model.empty_cache()` (`line 945`) on every item.
2. **DeltaNet state is non-rewindable:** `LinearStateCache { recurrent_state, conv_state }` (`model.rs:2287`) cannot be sliced backward from `N` tokens to an arbitrary `L < N`. Prefix state must be **snapshotted forward** at a clean prefix boundary before suffix tokens run.
3. **DeltaNet 64-token chunk alignment (`DELTANET_CHUNK_SIZE = 64`, `model.rs:1138,1478`):** `Qwen35LinearAttention::forward_inner` steps in chunks of `64` using `invert_unit_lower_tri_pow2`. Snapshotting at `snap_len = (raw_prefix_len.min(prompt_len - 1) / 64) * 64` (for `snap_len >= 64`) guarantees that prefix chunks `[0..64, ..., snap_len-64..snap_len]` and suffix chunks `[snap_len..snap_len+64, ...]` have **identical 64-row boundaries** to an uncached `[0..prompt_len]` prefill, eliminating float32 chunk-split drift while leaving `suffix_len = prompt_len - snap_len >= 1` so `forward_cached_last_token` always produces logits.
4. **Metal `FullKvCache` storage aliasing (`model.rs:589,810,2293`):** Metal's `FullKvCache` mutates `k` and `v` in-place via `Tensor::slice_set`. Calling `Tensor::clone()` shares `Arc<RwLock<Storage>>` and corrupts a cached snapshot. Snapshots MUST store immutable narrowed `[1, n_kv_heads, snap_len, head_dim]` tensors and allocate fresh `(k_buf, v_buf)` buffers via `slice_set` at `offset = 0` upon restore.
5. **Square causal-mask refusal (`metal/src/model.rs:784,829`, `cuda/src/model.rs:357`):** Both plugins currently error when `seq_len > 1 && cache.len > 0` because `causal_mask(seq_len)` is square `(1, 1, seq_len, seq_len)`. Suffix prefill (`seq_len > 1` on top of `prefix_len > 0` cached keys) requires a rectangular mask `prefix_causal_mask(prefix_len, seq_len, device)` of shape `(1, 1, seq_len, prefix_len + seq_len)` (`0.0` for `col <= prefix_len + row`, `f32::NEG_INFINITY` for `col > prefix_len + row`), with RoPE offset `pos = prefix_len`.

**Exact Wire Contract:**

1. **Request JSON (`vox-ml-cli` → plugin `generate_from_json`):**
   - Outbound `prompt_json` from `eval_local.rs:483` and `reasoning_eval.rs:526` is **not modified** (`item_checkpoint::item_hash(prompt_json)` stays identical).
   - `PromptRequest` adds optional `#[serde(default)] prefix_cache: Option<bool>` (default `None` → enabled unless `VOX_MENS_NO_PREFIX_CACHE=1`), plus control object `{"prefix_cache_clear": true}` returning `{"cleared": true}`.
2. **Response JSON (plugin `generate_from_json` & `batch_decode::format_response` → `vox-ml-cli`):**
   ```json
   {
     "generated_text": "fn add(a: int, b: int) -> int { a + b }\n",
     "prompt_tokens": 1204,
     "completion_tokens": 18,
     "prefill_ms": 94,
     "decode_ms": 382,
     "total_ms": 476,
     "prefill_tok_s": 12808.51,
     "decode_tok_s": 47.12,
     "stop_reason": "eos",
     "kv_prefix_cache_hit_tokens": 1088
   }
   ```
   - `stop_reason`: `"eos"` | `"max_tokens"` | `"empty_prompt"`.
   - `completion_tokens`: exact count of decoded non-EOS tokens emitted (avoiding re-tokenization).
   - `prompt_tokens`: computed once from the single `tokenizer.encode(prompt, true)` in `generate()` (eliminating today's duplicate `tokenizer.encode` call at `inference.rs:911`!).
3. **Checkpoint Cache Preservation Proof (`item_checkpoint.rs`):**
   - Header line 1 (`vox_eval_item_checkpoint.v1`): `checkpoint_inputs` (`eval_local.rs:396`), `reasoning_inputs` (`item_checkpoint.rs:57`), and `ADAPTER_SERVING` (`"nf4_base_plus_lora_arm v2"`) are **untouched** (`the_f32_checkpoint_key_is_unchanged` hash `febfd976...` stays invariant).
   - Item lines 2..N (`{"item": "<blake3>", "response": "<raw_json>"}`): legacy lines without timing fields deserialize cleanly via `#[serde(default)]` as `cached_items` (`timing = None`), while fresh generations populate `generated_items` (`timing = Some(...)`). Percentiles (`latency_ms_p50`, `latency_ms_p95`, `mean_decode_tok_s`) aggregate strictly over `generated_items` so checkpoint resumes never skew throughput metrics.

```rust
// crates/vox-plugin-mens-candle-{metal,cuda}/src/inference.rs
pub struct FrozenPrefixSnapshot {
    pub prefix_tokens: Vec<u32>,          // len == snap_len (multiple of 64, >= 64)
    pub layers: Vec<FrozenLayerPrefix>,   // immutable; never mutated via slice_set
}

pub enum FrozenLayerPrefix {
    Full { k: Tensor, v: Tensor },        // [1, n_kv_heads, snap_len, head_dim]
    Linear { recurrent_state: Tensor, conv_state: Option<Tensor> },
}

pub struct GenerationOutput {
    pub generated_text: String,
    pub prompt_tokens: usize,
    pub completion_tokens: usize,
    pub prefill_ms: u64,
    pub decode_ms: u64,
    pub total_ms: u64,
    pub prefill_tok_s: f64,
    pub decode_tok_s: f64,
    pub stop_reason: &'static str,        // "eos" | "max_tokens" | "empty_prompt"
    pub kv_prefix_cache_hit_tokens: usize,
}
```

---

### Pattern 2: Truthful 3-Axis Lane Stamping (`backend`, `spoke`, `data_slice`)

**What:** Eliminate the four-way overload of `"lane"` by stamping three orthogonal, machine-validated provenance fields across every training run artifact (`training_manifest.json`, `train-record.json`, and `adapter_card.json`).

**Current Defects Verified in `mens/runs/qwen3.8-27b/`:**
- `adapter_card.json:21-22` has `"train_lanes": [], "spokes": []` because `train_arm.rs:849-850` hardcodes empty `Vec::new()`!
- `training_manifest.json` lacks `backend`, `spoke`, and `data_slice_histogram` (forcing `hub-cards.yaml:13` to hardcode `default_spoke: vox-lang`).
- `train-record.json:21-22` has `"truncated_rows": null, "prompt_trimmed_rows": null` and lacks `backend` / `spoke` / `data_slice_histogram`.

**Exact 3-Axis Schema & Artifact Mapping:**

| Axis | Canonical Values | `training_manifest.json` (`v6`, backward-compat `#[serde(default)]`) | `train-record.json` (`vox_mens_train_record_v1`) | `adapter_card.json` (`AdapterCard`) |
|------|------------------|----------------------------------------------------------------------|--------------------------------------------------|-------------------------------------|
| **1. `backend`** | `"candle-metal"`, `"candle-cuda"`, `"candle-cpu"` | `"backend": "candle-metal"` | `"backend": "candle-metal"` | `"backend": "candle-metal"` |
| **2. `spoke`** | `"vox-lang"`, `"rust"`, `"tool-selection"`, `"argument-generation"`, `"harness"`, `"safety"` | `"spoke": "vox-lang"`, `"mix_config": "mens/config/mix-vox-lang.yaml"` | `"spoke": "vox-lang"` | `"spoke": "vox-lang"`, `"spokes": ["vox-lang"]` |
| **3. `data_slice`** | `vox.exec_verified`, `vox.compile_verified`, `vox.repair_trace`, `vox.docs_grounded_qa`, `harness.tool_select`, `harness.tool_args`, `harness.skill_dispatch`, `rust.authoring_verified`, `replay.reasoning` | `"data_slices": [...]`, `"data_slice_histogram": {"vox.exec_verified": 2340, ...}`, `"verification_histogram": {"exec_verified": 2340, ...}` | `"data_slices": [...]`, `"data_slice_histogram": {...}`, plus non-null `"truncated_rows"`, `"prompt_trimmed_rows"`, `"avg_val_loss_last_epoch"` | `"data_slices": [...]`, `"data_slice_histogram": {...}`, `"train_lanes": [...]` (legacy trigger aliases retained for back-compat) |

**Migration & Compatibility Rules:**
- `contracts/mens/memory-model.v1.yaml`: rename `lane:` to `backend:` while keeping `#[serde(alias = "lane")]` on the Rust deserializer in `crates/vox-populi/src/mens/tensor/memory_model.rs`.
- `vox_corpus::corpus::mix`: stamp `"data_slice"` + `"verification_tier"` on emitted JSONL rows while reading `row.get("data_slice").or_else(|| row.get("lane"))` for legacy sources, mapping legacy `"vox_codegen"` → `"vox.exec_verified"` / `"vox.compile_verified"`, `"vox_rust_authoring"` → `"rust.authoring_verified"`, `"vox_tool_selection"` → `"harness.tool_select"`, `"vox_argument_generation"` → `"harness.tool_args"`.
- `hub_card/facts.rs:657` (`active_spoke_id`) and `eval_gate/mod.rs:54` (`spokes_of_run`) **already** inspect `training_manifest["spoke"]`, `train_record["spoke"]`, and `adapter_card["spokes"]` first — so populating these fields immediately activates truthful spoke routing and gating with zero schema breakage!

---

### Pattern 3: Multi-Spoke Local & Hugging Face Hub Subfolder Layout (Zero Base Weight Duplication)

**What:** Store and publish multiple domain QLoRA adapters per base model under `spokes/<spoke>/` (`30–280 MB` each) while keeping merged full CausalLM weights (`18–54 GB`) **at most once** in the Qwen ladder repo root (for `vox-lang` standalone serving) and **never** in spoke subfolders or specialist spoke repos.

**Three Concrete Staging Bugs Discovered in `hub_sync.rs` (Must Fix in Phase `573`):**
1. **Missing PEFT inside `spokes/<spoke>/` when root has merged weights (`hub_sync.rs:918-936` vs `1162-1164`):** When `distribute_merged == true`, `stage_publish_bundle` writes PEFT to `stage_dir/peft/{adapter_config.json,adapter_model.safetensors}`, so `stage_publish_bundle_spoke` checking `stage_dir.join("adapter_config.json")` silently omits PEFT from `spokes/<spoke>/`! Fix: invoke `peft_export::export_peft_from_candle` directly into `stage_dir/spokes/<spoke>/` (`adapter_config.json` + `adapter_model.safetensors` at subfolder root so `PeftModel.from_pretrained(repo_id, subfolder="spokes/<spoke>")` always works).
2. **Filename mismatch (`hub_sync.rs:1167`):** `stage_publish_bundle_spoke` checks `"populi_train_record.json"`, whereas `train_record.rs:313` writes `"train-record.json"`. Fix to `"train-record.json"`.
3. **Incomplete spoke receipt & manifest set (`hub_sync.rs:1161-1169` vs `1689-1696`):** `pull_adapter_revision_with_spoke` expects `spokes/<spoke>/adapter_manifest.json`, which `stage_publish_bundle_spoke` omitted; `stage_publish_bundle_spoke` also omitted `gate_receipt.<spoke>.json`, `spoke_gates.json`, `collateral_damage_report.json`, and `suite_report.*.json`.

**Exact Hub Repository Layout (`<ns>/vox-mens-<model_slug>`):**
```
<namespace>/vox-mens-qwen3.8-27b/          # (or vox-mens-mimo-v2.6-9b, vox-mens-frognano-4b, vox-mens-qwen3guard-0.6b)
├── README.md & MODEL_CARD.md              # Multi-spoke table + per-spoke gate status + subfolder usage snippets
├── hf_sync_manifest.json                  # Merged file digest ledger across root + all published spokes/<spoke>/*
├── spoke_gates.json                       # Repo-wide rollup across ladder + all spokes trained on this base_pin
├── [model-00001-of-00012.safetensors ...] # ONLY on Qwen ladder root when vox-lang merged CausalLM exists; NEVER on specialist repos or under spokes/*
├── [peft/ ...]                            # Root vox-lang PEFT alias when merged weights occupy root
└── spokes/
    ├── vox-lang/
    │   ├── candle_qlora_adapter.safetensors
    │   ├── adapter_manifest.json
    │   ├── adapter_config.json            # HF PEFT config (base_model_name_or_path = pinned upstream SHA)
    │   ├── adapter_model.safetensors      # HF PEFT LoRA tensors
    │   ├── adapter_card.json              # adapter_sha256, spoke="vox-lang", spokes=["vox-lang"]
    │   ├── training_manifest.json
    │   ├── train-record.json
    │   ├── collateral_damage_report.json
    │   ├── gate_receipt.json
    │   ├── gate_receipt.vox-lang.json
    │   └── spoke_gates.json
    ├── rust/                              # ~35–140 MB total; zero base shard duplication
    │   ├── candle_qlora_adapter.safetensors
    │   ├── adapter_manifest.json
    │   ├── adapter_config.json
    │   ├── adapter_model.safetensors
    │   ├── adapter_card.json
    │   ├── training_manifest.json
    │   ├── train-record.json
    │   ├── suite_report.rust_bench.json
    │   ├── collateral_damage_report.json
    │   ├── gate_receipt.json
    │   ├── gate_receipt.rust.json
    │   └── spoke_gates.json
    ├── tool-selection/                    # (or `harness/` mono if mono beats split on agent_episodes)
    └── argument-generation/
```

**Preserving Sibling Spokes During Single-Spoke Push & Updating `vox-mens-index`:**
- When publishing a spoke run dir (`mens/runs/<slug>/spokes/<spoke>`), `stage_only_spoke_subfolder` stages `spokes/<spoke>/*` + updated root `spoke_gates.json`, `README.md`, `MODEL_CARD.md`, and merges the remote `HfSyncManifest.files` (retaining unchanged root weights and `spokes/<other>/*` entries while replacing `spokes/<spoke>/*`), then uploads via `upload_model_folder` (which sets no `delete_patterns`, leaving remote `spokes/<other>/*` untouched) and tags `v<N>`.
- `hub_repo.rs` adds `SPECIALIST_BASES` mapping (`MiMo-V2.6-Distill-Qwen-9B` → `vox-mens-mimo-v2.6-9b`, `FrogNano-4B-2609` → `vox-mens-frognano-4b`, `Qwen3Guard-Gen-0.6B` → `vox-mens-qwen3guard-0.6b`) with `distribute_merged = false`.
- `index_facts.rs` & `render_index_repo_files` (`<ns>/vox-mens-index`):
  - Populates `IndexRow.cells` (`vox-lang`, `rust`, `tool-selection`, `argument-generation`, `safety`) by scanning both `mens/runs/<rung>/` and `mens/runs/<rung>/spokes/<spoke>/` (plus remote `HfSyncManifest` spoke entries when `HubOnly`).
  - Adds `"specialist_spokes": Vec<SpecialistSpokeSyncRow>` to `ladder_index.json` (additive key preserving `"sizes"` for backward compatibility) and renders a dedicated "Specialist Domain Spokes" section in `vox-mens-index/README.md`.

---

### Pattern 4: Live Model-Driven Behavioral Spoke Gates (`eval_spoke.rs` + `run_gate.rs`)

**What:** Replace the synthetic `never_call`/`oracle` test-only stubs in `eval_spoke.rs` and the hardcoded `"vox-lang"` secondary receipt block in `run_gate.rs:209-250` with live MENS model evaluation and generalized per-spoke receipt emission.

1. **Dual XML `<tool_call>` + JSON Envelope Grading (`vox-eval::episode` & `eval_spoke.rs`):**
   - `Qwen3.5`, `Qwen3.8`, and `MiMo-V2.6-Distill-Qwen-9B` natively emit XML tool calls (`<tool_call><function=NAME><parameter=K>V</parameter></function></tool_call>`) alongside JSON tool envelopes. Extend `vox_eval::episode` tool-turn parser to normalize both XML `<tool_call>` and JSON envelopes before `toy_validate_schema` (`schema_validator`) runs so `tool-selection` and `argument-generation` are graded without format-mismatch false negatives.
2. **Live Checkpointed Spoke Runners (`eval_spoke.rs` + new CLI `vox-ml-cli mens eval-spoke`):**
   - `eval_agent_episodes_live(base_dir, adapter_dir, catalog, episodes, ck_root)`: runs `with_backend` sequentially (base first, unload, then adapter — **strictly 1 model on Metal at a time**), caches per-turn generations via `ItemCheckpoint`, and writes `suite_report.agent_episodes.json` (`n=72`, paired McNemar vs base).
   - `eval_rust_bench_live(base_dir, adapter_dir, items_path, ck_root)`: generates candidate Rust solutions on `base` then `adapter`, compiles/tests via `vox_corpus::corpus::rust_bench::run_item`, and writes `suite_report.rust_bench.json`.
3. **Generalized Multi-Spoke Receipt Loop (`run_gate.rs`):**
   - Replace lines `209–250` of `run_gate.rs` (which only checked `mens/config/eval-gates.yaml` for `"vox-lang"`) with a loop over `DomainProfilesFile::load` + `spokes_of_run(&run_dir, &profiles)`: for every applying spoke with an `eval_gate` policy (`eval-gates.yaml`, `eval-gates-rust.yaml`, `eval-gates-agents.yaml`), run `check_run(&run_dir, &spoke_policy_path)`, write `gate_receipt.<spoke>.json`, and recompute `spoke_gates.json`!
   - Flip `block: true` and `require_report: true` in `mens/config/eval-gates-agents.yaml` and `mens/config/eval-gates-rust.yaml` once live `eval-spoke` producers are wired in Phase `572`.

---

## Data Flow

### Request Flow (Prefix-Cached Eval + Checkpointing)

```
vox-ml-cli (`eval-local` / `eval-reasoning-compare` / `eval-spoke`)
    │  1. Sort prompts lexicographically (`eval_local.rs:458`)
    │  2. Check `ItemCheckpoint::has(prompt_json)` (`BLAKE3(prompt_json)`)
    │     ├── HIT  ─► parse cached JSON (`cached_items += 1`, no GPU call)
    │     └── MISS ─► `MlBackend::run_inference(handle, prompt_json)`
    ▼
`CandleMetalPlugin` / `CandleCudaPlugin` (`Mutex<InferenceEngine>`)
    │  3. `tokenizer.encode(prompt, true)` once -> `prompt_tokens`
    │  4. Lookup `HybridPrefixCache` at `snap_len = (lcp.min(len - 1) / 64) * 64`
    │     ├── HIT  ─► Restore `FrozenLayerPrefix` (`slice_set` into fresh `FullKvCache` + clone `LinearStateCache`)
    │     │           Forward ONLY `prompt_tokens[snap_len..]` at `pos = snap_len` with `prefix_causal_mask`
    │     └── MISS ─► Forward `0..snap_len`, freeze `FrozenPrefixSnapshot`, then forward `snap_len..len`
    │  5. Autoregressive single-token decode (`pos..pos+max_tokens`), tracking `prefill_ms`, `decode_ms`, `stop_reason`
    ▼
`ItemCheckpoint::record(prompt_json, response_json)` (`fsync`)
    ▼
Report & Gate Aggregator (`eval_local_report`, `suite_report`, `gate_receipt.<spoke>.json`, `spoke_gates.json`)
```

### State Management

```
mens/config/domain-profiles.yaml (Spoke SSOT)
    ↓ (`--domain <spoke>`)
run_train (`train_arm.rs` -> `gpu.rs` -> `CandleQloraBackend`)
    ↓ writes 3-axis truth (`backend`, `spoke`, `data_slice_histogram`)
training_manifest.json ──► train-record.json ──► adapter_card.json (`spokes: ["<spoke>"]`)
                                                        ↓
eval-local / eval-spoke / eval-collateral-damage (--sequential inner loop | fixed_n release)
                                                        ↓
gate_receipt.json + gate_receipt.<spoke>.json ──► spoke_gates.json
                                                        ↓
vox mens hub sync --push [--spoke <spoke>] ──► <ns>/vox-mens-<slug>/spokes/<spoke>/ + <ns>/vox-mens-index
```

### Key Data Flows

1. **Prefix-Cached Hybrid Evaluation:** On `heldout_bench_v2` (`166` items sharing a `~1,100`-token system prompt), item 1 prefills `[0..1088]` (`17` DeltaNet 64-token chunks), freezes `FrozenPrefixSnapshot` (`~38 MB` on `4B`, `~88 MB` on `27B`), and forwards the `~116`-token suffix; items `2..166` skip `1,088 * 165 = 179,520` prompt tokens (`~88%` prefill compute reduction) with identical greedy outputs.
2. **Inner-Loop vs Release Collateral Flow:** Inner-loop spoke ablations (Phase `574` harness mono-vs-split tournament) invoke `eval-collateral-damage --sequential` using `eval-gates-ladder.yaml`'s pre-registered `looks_fraction: [0.25, 0.5, 0.75, 1.0]` (`32` items per slice at Look 1 = `~4x` faster screening); winning release candidates complete `fixed_n` (`128 x 3`) so `verify_publish_gates` passes under the canonical ladder hash.
3. **Zero-Duplication Spoke Hub Sync:** `vox mens hub sync --push --spoke rust` reads `mens/runs/qwen3.8-27b/spokes/rust/`, verifies `gate_receipt.json` + `gate_receipt.rust.json` (`applies: true`, `state: "passed"`), exports PEFT directly into `spokes/rust/`, merges `spokes/rust/*` into remote `hf_sync_manifest.json` without re-uploading or duplicating `recombined_full/` shards, updates root `spoke_gates.json`, and refreshes `<ns>/vox-mens-index`.

---

## Scaling Considerations

| Scale / Hardware Tier | Architecture Adjustments |
|-----------------------|--------------------------|
| **Apple Silicon 128 GB Unified Memory (Primary Host)** | **Strictly 1 GPU process at a time.** `27B` QLoRA peaks at `28.5–73.5 GB`; `MiMo-9B` / `FrogNano-4B` peak at `33–42 GB`. Concurrent train+eval or base+adapter residency triggers macOS Jetsam/swap collapse. All GPU steps execute sequentially: unload `base` `MlModelHandle` before loading `adapter` `MlModelHandle`. |
| **Prefix Cache Memory Budget** | Cap `HybridPrefixCache` at **2 entries** (`<= 2,048` tokens per entry). Even on `Qwen3.8-27B` (`16` full-attention layers, `n_kv_heads=4, head_dim=256`, F32/BF16 + `48` DeltaNet states `[1, 32, 128, 128]`), 1 snapshot of `1,088` tokens occupies `< 180 MB` (`< 0.15%` of 128 GB unified RAM). |
| **Hugging Face Hub Storage & Bandwidth** | Keeping `recombined_full/` at most once in ladder repo root and shipping `spokes/<spoke>/` as LoRA + PEFT (`30–280 MB`) scales linearly at `< 1.2 GB` for 4 spokes instead of `216 GB` (`4 x 54 GB` merged `27B`). |

### Scaling Priorities

1. **First bottleneck — Redundant Prefill + Full-128 Collateral on Every Spoke Ablation:** Solved in Phase `570` (`HybridPrefixCache` + `--sequential` 32-item Look 1 screening) **before** any Phase `574` training runs launch, cutting per-ablation eval wall time by `3x–5x`.
2. **Second bottleneck — CPU/Unified-DRAM Contention During Active Metal Runs:** Follow the `v9.6` isolation invariant: never run `cargo build` or multi-threaded `rayon` jobs concurrently with an active Metal training or evaluation run; build all Rust binaries up front in CPU waves before entering serial GPU waves.

---

## Anti-Patterns

### Anti-Pattern 1: Cloning `FullKvCache` Directly on Metal

**What people do:** Derive `Clone` on `FullKvCache` (`model.rs:2292`) and store `cache.clone()` as the prefix snapshot.
**Why it's wrong:** `candle_core::Tensor::clone` is a shallow `Arc<Storage>` handle copy, and Metal's `attend_projected` (`model.rs:810`) mutates `cache.k` and `cache.v` **in-place** via `slice_set(&k_c, 2, cache.len)`. Item 2's suffix prefill and decode steps silently overwrite the cached buffer!
**Do this instead:** Store narrowed contiguous `[1, n_kv_heads, snap_len, head_dim]` immutable tensors in `FrozenLayerPrefix::Full`, and allocate fresh `(k_buf, v_buf)` buffers on every restore (`k_buf.slice_set(&frozen.k, 2, 0)`).

### Anti-Pattern 2: Arbitrary Non-64-Aligned LCP Splitting on Hybrid DeltaNet Models

**What people do:** Slice the prefix at any arbitrary token index `lcp` (including `lcp == prompt_tokens.len()`).
**Why it's wrong:** (a) If `lcp == prompt_tokens.len()`, `suffix_len == 0` and `forward_cached_last_token` has no input token from which to compute next-token logits; (b) if `lcp % 64 != 0`, `Qwen35LinearAttention::forward_inner` (`DELTANET_CHUNK_SIZE = 64`) changes its `2x2` block-triangular inversion boundaries relative to uncached prefill, causing subtle logit drift that breaks deterministic greedy checkpoint parity.
**Do this instead:** Clamp `max_snap = prompt_tokens.len().saturating_sub(1)` and snap down to `snap_len = (raw_prefix.min(max_snap) / 64) * 64` (`>= 64`). Verify zero greedy token divergence in a unit sameness gate.

### Anti-Pattern 3: Adding Prefix-Cache Flags to `checkpoint_inputs` or `prompt_json`

**What people do:** Pass `"prefix_cache": true` inside `eval_local.rs`'s `prompt_json` or bump `ADAPTER_SERVING` in `item_checkpoint.rs`.
**Why it's wrong:** `item_checkpoint.rs` hashes `inputs` for the file header (`line 227`) and hashes the exact `prompt_json` string for every item key (`line 366`). Touching either invalidates `>40` GPU-hours of existing `Qwen3.8-27B`, `9B`, and `4B` `.ckpt.jsonl` caches!
**Do this instead:** Enable `HybridPrefixCache` transparently inside `InferenceEngine` (controlled only by optional env `VOX_MENS_NO_PREFIX_CACHE=1` for A/B benchmarking) and emit timing fields strictly in the **response** JSON with `#[serde(default)]` readers.

### Anti-Pattern 4: Merging Base Weights Per Spoke or Overwriting Root `vox-lang` Artifacts

**What people do:** Point `--output-dir mens/runs/qwen3.8-27b` when training `--domain rust` or run `vox mens merge-qlora` for each spoke.
**Why it's wrong:** Overwrites the gated `vox-lang` root adapter/receipts and multiplies `18–54 GB` Safetensors blobs per spoke.
**Do this instead:** Train non-root spokes into `mens/runs/<model_slug>/spokes/<spoke>/`, keep `distribute_merged = false` for all spoke subfolder bundles and specialist base repos, and merge `HfSyncManifest.files` additively on Hub push.

---

## Integration Points

### External Services

| Service | Integration Pattern | Notes |
|---------|---------------------|-------|
| Hugging Face Hub (`hf-hub` 1.0) | `HFClient` via `vox_populi::mens::hub_sync` + Clavis `SecretId::HuggingFaceToken` (`require_clavis_hf_token` before any disk read) | `upload_model_folder` never sets `delete_patterns`, enabling additive `spokes/<spoke>/` uploads; `HfSyncManifest` must carry union of root + all published `spokes/*` file digests so `verify_pulled_adapter_dir` succeeds. |
| External Serving (`peft`, `vLLM`, `llama.cpp`) | `ExternalServingHandoffV1` + `spokes/<spoke>/{adapter_config.json,adapter_model.safetensors}` | `peft_export::export_peft_from_candle` strips `model.language_model.` prefix when base config is `Qwen3_5ForCausalLM` (`is_qwen3_5_causal_lm_config`). |
| Teacher Synthesis (`vox_actor_runtime::llm`) | Optional Stage-4 harness/rust episode gap-fill (if needed in Phase `574`) via model-agnostic `infer_with_retry` | Must obey `AGENTS.md` §Model-Agnostic LLM Boundary (zero vendor URLs, MIT/Apache-2.0 teachers only, Clavis secrets, `< 0.40` 8-gram + containment gate against all held-out + spoke eval suites). |

### Internal Boundaries

| Boundary | Communication | Notes |
|----------|---------------|-------|
| `vox-ml-cli` ↔ `vox-plugin-mens-candle-{metal,cuda}` | `abi_stable` `MlBackend::run_inference(&MlModelHandle, RStr) -> RResult<RString, RBoxError>` (`backend.rs:107`) | JSON string in / JSON string out; zero ABI struct layout changes required in `vox-plugin-api`. |
| `vox-ml-cli` ↔ `vox-populi` | Direct Rust library calls (`vox_populi::mens::{gate_policy,hub_repo,hub_sync,tensor::*}`) | Both `vox-populi::mens::tensor::manifest` and `vox-plugin-mens-candle-core::manifest` define `TrainingManifest` (kept separate by layer rule `L3` vs `L4`); add identical `#[serde(default)]` 3-axis fields to both structs! |
| `vox-ml-cli::eval_spoke` ↔ `vox-eval::episode` | Typed `Episode`, `Catalog`, `BoxedPolicy`, `SuiteReport` | Extend `vox_eval::episode` to parse both XML `<tool_call>` and JSON tool calls before JSON-Schema validation. |

---

## Phase & Wave Build Order (Phases `570`–`575`)

Continuing directly from `v9.6`'s completed **Phase `569`**, the milestone decomposes into **6 phases (`570`–`575`)**. Within every CPU code phase, Wave 1 plans are **100% file-disjoint** (`[PARALLEL-SAFE]`); every Apple Silicon Metal execution step is isolated into **`[SEQUENTIAL]` 1-GPU-at-a-time** waves.

### Phase `570`: Hybrid Prefix-KV + DeltaNet Eval Cache, Timing Wire Contract & Sequential Collateral Mode
*Goal: Land 64-aligned `HybridPrefixCache`, rectangular `prefix_causal_mask`, additive wire timing fields, failure-funnel KPIs, and `--sequential` collateral screening with zero `.ckpt.jsonl` cache invalidation before any new training or spoke eval runs.*

- **Wave 1 (`[PARALLEL-SAFE]`, file-disjoint CPU build + unit tests):**
  - **Plan `570-01` (Metal Plugin):** Touch ONLY `crates/vox-plugin-mens-candle-metal/src/{model.rs,inference.rs,batch_decode.rs}`. Add `prefix_causal_mask`, `FrozenLayerPrefix` / `HybridPrefixCache` (2-slot LRU, 64-token alignment, fresh `slice_set` buffer restore), additive timing + `stop_reason` + `kv_prefix_cache_hit_tokens` JSON fields, and CPU unit tests proving greedy token-for-token identity (`prefix_cache` on vs off) across GQA + Gated-DeltaNet layers.
  - **Plan `570-02` (CUDA Plugin Parity):** Touch ONLY `crates/vox-plugin-mens-candle-cuda/src/{model.rs,inference.rs}`. Mirror `prefix_causal_mask`, `HybridPrefixCache`, and additive JSON response fields + unit tests.
  - **Plan `570-03` (`vox-ml-cli` Eval Timing, Failure Funnel & `--sequential` Collateral):** Touch ONLY `crates/vox-ml-cli/src/commands/mens/{eval_local.rs,reasoning_eval.rs,reasoning_compare.rs}` (leaving `item_checkpoint.rs` untouched; add regression test asserting `checkpoint_inputs` and `reasoning_inputs` BLAKE3 keys are unchanged). Parse optional response timing fields (`cached_items` vs `generated_items`, `latency_ms_p50/p95`, `mean_decode_tok_s`, `truncation_rate`), emit failure-funnel rates (`no_code_rate`, `parse_fail_rate`, `typecheck_fail_rate`, `anti_stub_fail_rate`, `assertion_fail_rate`, `pass_exec_rate`), and expose `--sequential` (`SequentialMcnemarV1` Look 1–4 early stopping) for inner-loop collateral runs.
- **Wave 2 (`[SEQUENTIAL]`, 1-GPU Metal verification):**
  - **Plan `570-04`:** Build release `vox-ml-cli` + `vox-plugin-mens-candle-metal`; run A/B Metal benchmark on `Qwen3.5-4B` (`heldout_bench_v2_canary`) verifying `kv_prefix_cache_hit_tokens > 0`, `>= 3x` prefill speedup, `0` greedy token mismatches, and intact `.ckpt.jsonl` resume (`contracts/reports/mens-prefix-kv-benchmark-v97.json`).

### Phase `571`: Truthful 3-Axis Lane Stamping (`backend`, `spoke`, `data_slice`) & Domain Profile Cleanup
*Goal: Eliminate overloaded `"lane"` ambiguity across configs and stamp `backend`, `spoke`, and `data_slice_histogram` into `training_manifest.json`, `train-record.json`, and `adapter_card.json` (100% CPU-only).*

- **Wave 1 (`[PARALLEL-SAFE]`, file-disjoint):**
  - **Plan `571-01` (Domain Profiles, Mix Configs & Memory Model Alias):** Touch ONLY `contracts/mens/memory-model.v1.yaml`, `crates/vox-populi/src/mens/tensor/{memory_model.rs,domain_profiles.rs,spoke_validate.rs}`, and `mens/config/{domain-profiles.yaml,mix.yaml,mix-vox-lang.yaml,mix-rust.yaml,mix-agents.yaml}`. Rename `memory-model.v1.yaml` `lane:` → `backend:` (`#[serde(alias = "lane")]`), retire `"Lane G"`, unify `mix.yaml`/`mix-vox-lang.yaml` onto `dogfood_v7` + `verified_vox_codegen_v2`, drop `vox_rust_review` from `mix-rust.yaml`, and add `safety` QLoRA spoke profile (`Qwen3Guard-Gen-0.6B`) to `domain-profiles.yaml`.
  - **Plan `571-02` (Manifest, Config & AdapterCard Structs + Corpus Slice Histogram):** Touch ONLY `crates/vox-corpus/src/corpus/mix/mod.rs`, `crates/vox-plugin-mens-candle-core/src/{config.rs,manifest.rs}`, and `crates/vox-populi/src/mens/tensor/{training_config.rs,manifest/mod.rs,adapter_card.rs}`. Add `compute_data_slice_histograms(train_jsonl)` (`data_slices`, `data_slice_histogram`, `verification_histogram`) and add `#[serde(default)]` `backend`, `spoke`, `mix_config`, `data_slices`, `data_slice_histogram`, `verification_histogram` fields to both `TrainingManifest` copies and `AdapterCard`.
- **Wave 2 (`[SEQUENTIAL]`, CLI wiring):**
  - **Plan `571-03` (`vox-ml-cli` Train Arm & Record Stamping):** Touch ONLY `crates/vox-ml-cli/src/commands/mens/populi/{train_arm.rs,train_record.rs}` and `crates/vox-ml-cli/src/commands/schola/train/gpu.rs`. Populate all 3 axes in `LoraTrainingConfig`, `train-record.json` (including non-null `truncated_rows`, `prompt_trimmed_rows`, `avg_val_loss_last_epoch`), and `write_local_adapter_card` (fixing `spokes: Vec::new()` → `vec![spoke]`), plus back-stamp existing `mens/runs/qwen3.*/` `vox-lang` cards with verified lineage tests.

### Phase `572`: Live Behavioral Spoke Suites (`agent_episodes` + `rust_bench`) & Generalized `spoke_gates.json`
*Goal: Wire live model inference into `eval_spoke.rs`, support XML `<tool_call>` + JSON grading, generalize `run_gate.rs` to all spokes, and capture base-model spoke baselines sequentially on Metal.*

- **Wave 1 (`[PARALLEL-SAFE]`, file-disjoint):**
  - **Plan `572-01` (XML `<tool_call>` Parser & Live `eval-spoke` CLI):** Touch ONLY `crates/vox-eval/src/episode.rs` and `crates/vox-ml-cli/src/commands/mens/{eval_spoke.rs,mod.rs,populi/action.rs,populi/dispatch.rs}`. Add dual XML `<tool_call>` + JSON tool parser in `vox_eval::episode`, implement live `with_backend` + `ItemCheckpoint` runners for `agent_episodes` (`n=72`) and `rust_bench` (`suite_report.{agent_episodes,rust_bench}.json`), and expose `vox-ml-cli mens eval-spoke`.
  - **Plan `572-02` (Generalized Multi-Spoke `eval-gate` & Blocking Policies):** Touch ONLY `crates/vox-ml-cli/src/commands/mens/eval_gate/{mod.rs,run_gate.rs,check_run.rs}` and `mens/config/{eval-gates-agents.yaml,eval-gates-rust.yaml}`. Generalize `run_gate.rs:209-250` from hardcoded `"vox-lang"` to iterate over all applying spokes (`gate_receipt.<spoke>.json` + `spoke_gates.json`), extend leakage firewall `HELDOUT_SUITE_RELS` to include `agent_episodes/episodes.v1.jsonl` and `rust_bench`, and enable `block: true`, `require_report: true` on `eval-gates-agents.yaml` and `eval-gates-rust.yaml`.
- **Wave 2 (`[SEQUENTIAL]`, 1-GPU Metal baseline capture):**
  - **Plan `572-03`:** Sequentially score base models (1 model resident on Metal at a time, prefix-KV cache active) on `agent_episodes` (`n=72`) and `rust_bench` (`Qwen3.5-4B`, `FrogNano-4B-2609`, `MiMo-V2.6-Distill-Qwen-9B`, `Qwen3.8-27B`), saving reusable `.ckpt.jsonl` base caches.

### Phase `573`: Multi-Spoke Local & Hugging Face Hub Layout (`spokes/<spoke>/`, Specialist Slugs & `vox-mens-index`)
*Goal: Fix the 3 `stage_publish_bundle_spoke` defects, support specialist spoke repos without merged weight duplication, preserve sibling `spokes/<other>/*` in `HfSyncManifest`, and render the multi-spoke grid on `vox-mens-index`.*

- **Wave 1 (`[PARALLEL-SAFE]`, file-disjoint):**
  - **Plan `573-01` (`hub_repo.rs`, `hub_sync.rs`, `hub_cards_push.rs`):** Touch ONLY `crates/vox-populi/src/mens/{hub_repo.rs,hub_sync.rs,hub_cards_push.rs}`. Add specialist base slugs (`vox-mens-mimo-v2.6-9b`, `vox-mens-frognano-4b`, `vox-mens-qwen3guard-0.6b`) + `"safety"` in `KNOWN_SPOKES`; fix `stage_publish_bundle_spoke` (direct PEFT export into `spokes/<spoke>/`, `"train-record.json"`, `adapter_manifest.json`, `gate_receipt.<spoke>.json`, `spoke_gates.json`, `suite_report.*.json`, `distribute_merged = false` for non-root spokes); merge sibling `spokes/<other>/*` entries into `HfSyncManifest` on single-spoke push.
  - **Plan `573-02` (`hub_card/` & `vox-mens-index` Multi-Spoke Grid):** Touch ONLY `crates/vox-populi/src/mens/hub_card/{facts.rs,card_facts.rs,index_facts.rs,config.rs}`, `mens/config/hub-cards.yaml`, and `crates/vox-populi/templates/hub/`. Add `rust`, `tool-selection`, `argument-generation`, `harness`, and `safety` entries to `hub-cards.yaml`, aggregate multi-spoke `spoke_gates.json` across `mens/runs/<slug>/spokes/*`, and emit `specialist_spokes` in `ladder_index.json` + `vox-mens-index/README.md`.

### Phase `574`: Spoke Corpus Curation, Harness Tournament & Serial Metal Multi-Spoke QLoRA Training
*Goal: Curate verified zero-leakage corpora for non-`vox-lang` spokes and train + gate all active spokes sequentially on Metal (strictly 1 GPU process at a time).*

- **Wave 1 (`[PARALLEL-SAFE]`, CPU-only corpus preparation):**
  - **Plan `574-01`:** Build & decontaminate (`< 0.40` 8-gram Jaccard + containment vs all 6 held-out suites + `agent_episodes` + `rust_bench`) verified spoke training corpora (`rust.authoring_verified` cargo-checked pairs, `harness.tool_select` + `harness.tool_args` schema-verified XML/JSON episodes, and `safety` policy pairs) with provenance reports under `contracts/reports/`.
- **Wave 2 (`[SEQUENTIAL]`, strictly 1-GPU-at-a-time on Metal — NEVER parallel):**
  - **Plan `574-02` (`[SEQUENTIAL]` GPU Slot 1 — Harness Mono-vs-Split Tournament):** Train `harness` mono vs decomposed `tool-selection` + `argument-generation` on `FrogNano-4B-2609` / `MiMo-V2.6-Distill-Qwen-9B` (`mens/runs/<slug>/spokes/<spoke>/`), evaluate sequentially on `agent_episodes` (`n=72`) + `--sequential` collateral, promote the empirically winning topology to full `fixed_n` collateral & `gate_receipt.<spoke>.json` (`state: "passed"`).
  - **Plan `574-03` (`[SEQUENTIAL]` GPU Slot 2 — `rust` Authoring Spoke):** Train QLoRA `rust` spoke (`--domain rust`) into `spokes/rust/`, run live `eval-spoke` (`rust_bench`) + collateral gate, and verify `gate_receipt.rust.json` (`state: "passed"`).
  - **Plan `574-04` (`[SEQUENTIAL]` GPU Slot 3 — `safety` Guardrail Spoke):** Train/gate `safety` spoke on `Qwen3Guard-Gen-0.6B` (`mens/runs/qwen3guard-0.6b/spokes/safety/`) and roll up root `spoke_gates.json` across all ladder and specialist directories.

### Phase `575`: Gated Multi-Spoke Hugging Face Hub Release, `vox-mens-index` Sync & Final Verification
*Goal: Publish gated spoke adapter bundles to Hugging Face Hub (zero merged weight duplication), update `<ns>/vox-mens-index` & playground Space, run `/gsd-code-review --fix`, and publish final `v9.7` flywheel telemetry report.*

- **Wave 1 (`[SEQUENTIAL]`):**
  - **Plan `575-01`:** Execute `vox mens hub sync --push --spoke <spoke>` across passing spokes, verify remote `hf_sync_manifest.json` + `spoke_gates.json` + `PeftModel` subfolder layout (`< 300 MB` per spoke, zero duplicated base shards), refresh `<ns>/vox-mens-index`, run `/gsd-code-review --fix` + `vox-arch-check`, and write `contracts/reports/mens-v97-spokes-and-prefix-eval-report.json`.

---

## Sources

- `docs/src/architecture/mens-eval-flywheel-and-lanes-claude-handoff-2026-11-20.md` (§3–§6: hub-and-spokes base selection, 3-axis training lane resolution, prefix-KV reset bug at `inference.rs:945`, additive timing schema)
- `docs/src/architecture/where-things-live.md` (L0–L5 crate boundaries and plugin `cdylib` rules)
- `mens/runs/qwen3.8-27b/{spoke_gates.json,training_manifest.json,train-record.json,adapter_card.json}` (empirical verification of empty `spokes`/`train_lanes` arrays and `vox_mens_spoke_gates_v1` schema)
- `crates/vox-plugin-mens-candle-metal/src/{inference.rs,model.rs,backend.rs,batch_decode.rs}` & `crates/vox-plugin-mens-candle-cuda/src/{inference.rs,model.rs}` (`InferenceEngine`, `Qwen35LayerCache`, `FullKvCache::slice_set`, `DELTANET_CHUNK_SIZE = 64`, `attend_projected` causal mask checks)
- `crates/vox-ml-cli/src/commands/mens/{item_checkpoint.rs,eval_local.rs,reasoning_eval.rs,eval_spoke.rs,eval_gate/run_gate.rs,populi/train_arm.rs,populi/train_record.rs}`
- `crates/vox-populi/src/mens/{hub_repo.rs,hub_sync.rs,hub_cards_push.rs,gate_policy.rs,tensor/domain_profiles.rs,tensor/spoke_validate.rs,tensor/adapter_card.rs,hub_card/facts.rs,hub_card/card_facts.rs,hub_card/index_facts.rs}`
- `contracts/mens/{spoke-gate-state.v1.schema.json,gate-receipt.v2.schema.json,memory-model.v1.yaml}`

---
*Architecture research for: Milestone `v9.7` (`mens-spokes-and-prefix-eval-v97`)*
*Researched: 2026-11-30*
