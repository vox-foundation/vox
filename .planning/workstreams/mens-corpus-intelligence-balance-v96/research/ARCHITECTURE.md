# Milestone v9.6 Architecture & Pipeline Integration (`dogfood_v7`)

**Workstream:** `mens-corpus-intelligence-balance-v96`
**Scope:** Zero-split-brain corpus ingestion, structural deduplication, model-agnostic MIT/Apache-2.0 teacher gap-fill synthesis, execution-harness verification, `CARGO_TARGET_DIR` live-GPU isolation, `mens/config/mix.yaml` wiring, adaptive ladder routing (`0.8B`–`27B`), and Hugging Face Hub dataset/model `v2` sync.

---

## 1. Current State Diagnosis: Why `v5` / `v9.4` / `v6` Drifted into Split-Brain

Inspection of `crates/vox-corpus`, `crates/vox-ml-cli`, and `mens/config/mix.yaml` reveals four structural seams that caused split-brain and template bloat prior to `v9.6`:

1. **Test-Module Imprisonment (`v9.4`):**
   - `crates/vox-ml-cli/src/commands/mens/v94_eval_corpus.rs` (lines 68–69 of `mens/mod.rs`), `v94_synth_exec.rs`, and `v94_teacher_distill.rs` (`#[ignore] fn distill_v94_mit_teacher_rows`) are compiled **only under `#[cfg(test)]`**. They are invisible to `vox-ml-cli mens corpus --help`, `vox-corpus` library consumers, and the Vox Axis GUI `MensCorpusStudioPanel` (`crates/vox-orchestrator-mcp/src/gui_ops/mens_corpus.rs`).
2. **Subprocess vs. In-Process Oracle Duplication (`v5` vs. `v9.4`):**
   - `crates/vox-corpus/examples/gen_dogfood_v5.rs` (lines 1132–1151) writes temporary `.vox` files and spawns `target/debug/vox run --interp` subprocesses for every candidate `<think>` trace, whereas `crates/vox-ml-cli/src/commands/mens/metrics.rs` (`verify_completion_with_harness`, lines 560–703) runs `vox_compiler::pipeline::run_frontend_str` + bounded `vox_compiler::eval::Interpreter::new(100_000)` (`max_eval_depth = 96`, `max_string_bytes = Some(1_048_576)`) in-process on a 16 MiB thread stack. Because `vox-corpus` already depends on `vox-compiler` (`crates/vox-corpus/Cargo.toml` line 18), spawning external `vox` binaries is unnecessary and couples corpus generation to `target/debug/vox`.
3. **Exact-Hash Dedup Missed 55-Clone Parametric Loops:**
   - `v94_synth_exec.rs` generates parametric families of 55 near-identical functions per loop (`rover_nav_0_b4`..`rover_nav_54_b8` at line 1737, `hvac_fsm_0_band`..`54` at line 1798, `lockout_fsm_0_t2`..`54` at line 1843, `kv_sum_key_0`..`54` at line 1903, `delim_depth_0`..`54` at line 1961, `fmt_ident_norm_0`..`54` at line 2012).
   - `CorpusAccumulator::try_push` (`v94_eval_corpus.rs` line 265) and `dedup_key` (`crates/vox-corpus/src/corpus/mix/mod.rs` line 629) hash raw whitespace-normalized text (`sha_hex(normalize_code_key(trimmed))` / `xxh3_64`), so changing `rover_nav_31_b5` to `rover_nav_32_b6` bypassed deduplication completely and flooded `verified_vox_codegen_v2.jsonl` with ~2,100 template clones.
4. **`mens/config/mix.yaml` Bypassed by Explicit `--data-dir`:**
   - `vox_corpus::training::mix_prepare::refresh_train_contract_override_from_mix` (`crates/vox-corpus/src/training/mix_prepare.rs` lines 72–88) only executes `mens/config/mix.yaml` when `--data-dir` resolves to canonical `target/dogfood`. Training runs invoked with `--data-dir target/dogfood_v6` bypassed `mix.yaml` (`sources[0]: target/dogfood/train.jsonl`, `output: target/dogfood/train_mixed.jsonl`), leaving `mix.yaml`, `train_arm.rs`'s `mens/data/train_full_backup.jsonl` snapshot (line 601), and GUI Corpus Studio out of sync with the corpus actually trained on Metal.
   - Additionally, `eval_gate::leakage::TEXT_LEAK_THRESHOLD` (`crates/vox-ml-cli/src/commands/mens/eval_gate/leakage.rs` line 257) is `0.50`, whereas `gen_dogfood_v5.rs` (line 1215) and `v9.6` require strict **`< 0.40`** 8-gram Jaccard against all held-out codegen and reasoning benchmarks.

---

## 2. Zero-Split-Brain Crate & Module Boundaries (Zero `Cargo.toml` / `layers.toml` Churn)

Per `docs/src/architecture/layers.toml`, both `vox-corpus` (`layer = 3`, library, `max_loc = 15_000`) and `vox-ml-cli` (`layer = 3`, binary, `max_loc = 20_000`) sit at **Layer 3**, and every file remains under the 500 non-blank-line `arch/god_object` ceiling:

- **`crates/vox-corpus` (Pure CPU Library — SSOT for Contracts, Normalization, Dedup, In-Process Oracle, Decontamination & Mix):**
  - Already depends on `vox-compiler`, `vox-eval`, `vox-bounded-fs`, `xxhash-rust`, `rayon`, `regex`, `rand`, `serde_json`, `serde_yaml`. **Zero new crate dependencies or `Cargo.lock` edits required.**
  - New cohesive submodule tree `crates/vox-corpus/src/corpus/v7/`:
    - `crates/vox-corpus/src/corpus/v7/mod.rs` — public pipeline facade (`BuildV7Config`, `BuildV7Report`, `build_dogfood_v7`).
    - `crates/vox-corpus/src/corpus/v7/ingest.rs` — streaming reader & schema normalizer for heterogeneous sources (`target/dogfood_v4/train.jsonl`, `target/dogfood_v5/train.jsonl`, `mens/data/verified_vox_codegen_v2.jsonl`, `mens/data/train_mixed_*.jsonl`, `mens/data/mix_sources/mit_teacher_*.jsonl`) into canonical `vox_dogfood_v1` rows (`prompt`, `response`, systemless `messages`, `lane`, `category`, `response_mode`, `task_family`, `origin`, `source`, `rating`, `mix_weight`).
    - `crates/vox-corpus/src/corpus/v7/structural_dedup.rs` — AST/lexer α-skeleton canonicalizer + parametric clone family capper (`rover_nav_*`, `delim_depth_*`, `hvac_fsm_*`, `lockout_fsm_*`, `kv_sum_key_*`, `fmt_ident_norm_*`) + token 8-gram Jaccard near-duplicate clusterer.
    - `crates/vox-corpus/src/corpus/v7/harness_oracle.rs` — shared in-process compiler + bounded `vox_compiler::eval::Interpreter` verifier on a 16 MiB scoped stack (unifies `vox-ml-cli`'s `verify_completion_with_harness` and `gen_dogfood_v5.rs`'s `<think>` integer answer verifier without spawning external `vox` processes; enforces `canary::rejects_at_ingest`, balanced delimiters, zero stubs, negative-constraint adherence, and `__vox_eval_harness` / `@test` / `main()` execution).
    - `crates/vox-corpus/src/corpus/v7/decontaminate.rs` — strict `< 0.40` normalized word 8-gram Jaccard **and** `< 0.40` containment filter against all six held-out sets (`mens/data/heldout_bench/manifest.json`, `mens/data/heldout_bench_v2/manifest.json`, `mens/data/heldout_bench_v2_canary/manifest.json`, `mens/data/vox_think/reasoning.jsonl`, `mens/data/gsm8k_think/reasoning.jsonl`, `mens/data/math500_think/reasoning.jsonl`).
- **`crates/vox-ml-cli` (Default `mens-base` Feature — Async LLM Teacher CLI + `vox mens corpus` Subcommands):**
  - Already depends on `vox-corpus`, `vox-actor-runtime`, `vox-secrets`, `vox-crypto` under `default = ["mens-base"]` (**no `--features gpu` required**).
  - Promote teacher synthesis out of `#[cfg(test)]` into `crates/vox-ml-cli/src/commands/corpus/`:
    - `crates/vox-ml-cli/src/commands/corpus/distill_gaps.rs` — `vox-ml-cli mens corpus distill-gaps` subcommand using `crate::commands::corpus::synth::FacadeBackend` (`vox_actor_runtime::llm::infer_with_retry`) with strict MIT/Apache-2.0 teacher model allowlisting, Clavis secret resolution, hard USD spend gate (`--apply` required; dry-run plan by default), 1-turn compiler/harness diagnostic repair, `vox_corpus::corpus::v7::harness_oracle`, `< 0.40` held-out leakage rejection, and crash-safe `append_jsonl` to `mens/data/mix_sources/mit_teacher_gapfill_v96.jsonl`.
    - `crates/vox-ml-cli/src/commands/corpus/build_v7.rs` — thin CLI wrapper `vox-ml-cli mens corpus build-v7` invoking `vox_corpus::corpus::v7::build_dogfood_v7`, executing `mens/config/mix.yaml`, syncing `target/dogfood_v7/train.jsonl` and `target/dogfood/train_mixed.jsonl`, and emitting `target/dogfood_v7/v7_stats.json` + `contracts/reports/mens-corpus-v7-provenance.json`.
    - Update `crates/vox-ml-cli/src/commands/mens/metrics.rs` (`verify_completion_with_harness`) to delegate its core compiler+interpreter check to `vox_corpus::corpus::v7::harness_oracle` (single oracle SSOT across corpus build and `eval-local`).

---

## 3. Isolated Build Directory & Live Metal GPU Protection Rules (`task-27614`)

While `4B` (`task-27614`: `./target/release/vox-ml-cli mens train --preset qwen35_4b ... --data-dir target/dogfood_v6`) is actively running on Apple Silicon Metal, every build and corpus operation MUST obey five invariants grounded in `.cargo/config.toml`, `crates/vox-cargo-shim/src/main.rs`, `crates/vox-build-queue/src/resolve.rs`, and `crates/vox-ml-cli/src/commands/mens/plugin_heal.rs`:

### Rule 1: Pin Both `CARGO_TARGET_DIR` and `--target-dir` to `target/v96_corpus_tools`
- `.cargo/config.toml` line 95 sets `[env] CARGO_TARGET_DIR = { value = "target", relative = true }` without `force = true`.
- `vox-build-queue::resolve::effective_target_dir` (`crates/vox-build-queue/src/resolve.rs` lines 135–145) checks `--target-dir` before `--` first and `CARGO_TARGET_DIR` in `child_env` second, hashing that resolved path (`target_hash`) for `vox-cargo-shim`'s per-target `FairQueue` lock (`crates/vox-cargo-shim/src/main.rs` line 273).
- Placing `v96_corpus_tools` **inside** `target/` (`target/v96_corpus_tools`) achieves three guarantees simultaneously:
  1. **Zero Binary Clobber:** Never touches `target/release/vox-ml-cli`, `target/release/deps/*`, or `target/.cargo-lock` while `task-27614` runs.
  2. **Zero `vox-arch-check` / Git Noise:** `target/` is already `.gitignore`d and is a built-in pruned directory in `vox-arch-check` (`docs/src/architecture/layers.toml` line 32), whereas a top-level `target_v96/` directory would be walked by Rule 9/11 unless `layers.toml` were edited.
  3. **Separate Broker Queue:** `vox-cargo-shim` computes an independent `FairQueue` lock for `target/v96_corpus_tools`.

### Rule 2: Build Strictly Without `--features gpu` or `mens-candle-metal`
- `vox-ml-cli` defaults to `default = ["mens-base"]` (`crates/vox-ml-cli/Cargo.toml` line 14).
- Never pass `--features gpu` or `--features mens-candle-metal` when building corpus tools while `4B` trains:
  - Avoids compiling `candle-core`, `vox-tensor`, `vox-quantize`, or `vox-plugin-host`.
  - Statically excludes `plugin_heal::ensure_metal_plugin` (`crates/vox-ml-cli/src/commands/mens/plugin_heal.rs` line 30, `#![cfg(feature = "gpu")]`), guaranteeing nothing calls `vox plugin install mens-candle-metal` or touches the loaded Metal `.dylib`.
  - Guarantees zero `MTLCreateSystemDefaultDevice` calls during unit tests (`hw-probe-live-test` is opt-in off at `Cargo.toml` line 40).

### Rule 3: Invoke the Isolated Binary Directly (Bypass `vox` Parent Handshake)
- `vox` resolves sibling/`~/.vox/bin`/`PATH` `vox-ml-cli` and injects `VOX_PARENT_BUILD_ID` (`crates/vox-cli-core/src/ml_cli_handshake.rs` line 15).
- Always run corpus commands directly via `./target/v96_corpus_tools/debug/vox-ml-cli mens corpus ...` (or `release/vox-ml-cli` under `target/v96_corpus_tools`), never via `./target/release/vox-ml-cli` or `vox mens ...` while `4B` runs.

### Rule 4: Throttle Host CPU & Unified-Memory Bandwidth During `4B` Training
- On Apple Silicon unified memory, 100% CPU `rustc` / `rayon` saturation starves Metal command buffer submission and unified DRAM bandwidth for `task-27614`.
- Cap build and corpus verification concurrency while `task-27614` is alive:
  - Build/test: `CARGO_TARGET_DIR=target/v96_corpus_tools timeout 900s cargo test --target-dir target/v96_corpus_tools -j 4 -p vox-corpus`
  - CLI build: `CARGO_TARGET_DIR=target/v96_corpus_tools timeout 900s cargo build --target-dir target/v96_corpus_tools -j 4 -p vox-ml-cli`
  - Corpus run: `RAYON_NUM_THREADS=4 ./target/v96_corpus_tools/debug/vox-ml-cli mens corpus build-v7`

### Rule 5: Post-`4B` Binary Promotion Only When Metal Is Idle
- Only **after** `task-27614` (`4B` QLoRA) terminates cleanly and `mens/runs/qwen3.5-4b/train-record.json` + adapter artifacts are flushed may `target/release/vox-ml-cli` be rebuilt with `--features gpu,mens-candle-metal` (if any GPU-facing subcommand changed; note that if all `v9.6` Rust changes stay in `vox-corpus` + `vox-ml-cli` `mens-base` corpus modules, existing `./target/release/vox-ml-cli` can already train/eval `--data-dir target/dogfood_v7` immediately without even needing a GPU binary rebuild, though rebuilding once Metal is idle restores full parity).

---

## 4. End-to-End `dogfood_v7` Data Flow & Pipeline Architecture

```mermaid
flowchart TD
    subgraph S1["Stage 1: Multi-Source Ingest & Normalization (vox_corpus::corpus::v7::ingest)"]
        A1["target/dogfood_v4/train.jsonl"]
        A2["target/dogfood_v5/train.jsonl\n(467 verified <think> + 128 math replay)"]
        A3["mens/data/verified_vox_codegen_v2.jsonl\n(humaneval + repo pool + v94 synth + rft_v94)"]
        A4["mens/data/train_mixed_{vox_lang,agents,tool_selection,argument_generation,harness}.jsonl"]
    end

    subgraph S2["Stage 2: Structural & Near-Dup Pruning (structural_dedup.rs)"]
        B1["Lexer alpha-skeleton hash\n(strip _32_b6 / _39 numeric clone suffixes)"]
        B2["Parametric template family cap\n(<= 3 distinct variants per AST skeleton)"]
        B3["Within-lane 8-gram Jaccard cluster prune\n(drop >= 0.70 near-duplicates)"]
    end

    subgraph S3["Stage 3: Model-Agnostic Gap-Fill Teacher Synthesis (distill_gaps.rs)"]
        C1["vox_actor_runtime::llm::infer_with_retry\n(FacadeBackend, MIT/Apache-2.0 allowlist, Clavis)"]
        C2["1-turn diagnostic repair loop\n(compiler + __vox_eval_harness errors)"]
        C3["mens/data/mix_sources/mit_teacher_gapfill_v96.jsonl"]
    end

    subgraph S4["Stage 4: Oracle Gate, Decontamination & Mix Wiring"]
        D1["100% In-Process Harness Oracle\n(harness_oracle.rs: 16 MiB stack, Interpreter)"]
        D2["Strict < 0.40 8-gram Jaccard & Containment\nvs 6 Held-Out Benchmarks/Slices"]
        D3["mens/config/mix.yaml\n(vox_corpus::corpus::mix::run_mix_with_options)"]
        D4["target/dogfood_v7/train.jsonl\n+ target/dogfood/train_mixed.jsonl\n+ v7_stats.json + mens-corpus-v7-provenance.json"]
    end

    A1 & A2 & A3 & A4 --> B1 --> B2 --> B3 --> D1
    C1 --> C2 --> C3 --> D1
    D1 --> D2 --> D3 --> D4
```

### Stage-by-Stage Contracts

1. **Stage 1 — Multi-Source Ingest & Canonical Schema (`ingest.rs`):**
   - Reads all high-value sources without mutating inputs:
     - `mens/data/verified_vox_codegen_v2.jsonl` (human repo pool, `training_eligible: true` `humaneval-vox`, `mit_teacher_rft_v94`, and raw `v94_synth_exec` candidates prior to clone pruning).
     - `target/dogfood_v5/train.jsonl` (extracting the `467` interpreter-verified `<think>` state/literal-debug/invariant traces and `128` `reasoning_replay` math collateral rows) + unique non-`<think>` codegen/docs/tooling pairs from `target/dogfood_v4/train.jsonl`.
     - `mens/data/train_mixed_{vox_lang,tool_selection,argument_generation,agents,harness}.jsonl` (`train_mixed_rust.jsonl` / `vox_rust_expert_cross` remains excluded per `mix.yaml` line 91 so `vox-lang` adapters never regress into Rust syntax).
   - Normalizes every record to `vox_dogfood_v1` with matching `prompt`, `response`, and systemless 2-turn `messages: [{"role":"user",...},{"role":"assistant",...}]` (matching Qwen3.5/3.8 native `<think>` template expectations in `vox-tensor/src/data.rs`), preserving `origin`, `source`, `lane`, `category`, `response_mode`, `task_family`, and `rating`.

2. **Stage 2 — Structural & Template-Clone Deduplication (`structural_dedup.rs`):**
   - **AST / Token α-Skeleton Key:** Lexes `.vox` code via `vox_compiler::lexer::lex`, normalizes user identifiers (`rover_nav_32_b6`, `bound_32`, `delim_depth_39` -> positional `id_0`, `id_1`, ...) and collapses numeric/string literals (`int_lit`, `str_lit`) while preserving all Vox keywords (`fn`, `query`, `mutation`, `type`, `match`, `for`, `while`, `if`, `else`, `return`, `and`, `or`, `not`), operators, and stdlib method names (`.split`, `.chars`, `.push`, `.unwrap`, etc.).
   - **Template Family Quota:** Groups synthetic rows (`origin != "human"`) by `(category, skeleton_xxh3_128)`. Caps any single parametric AST skeleton at **`max_per_skeleton = 2..3`** (selecting highest construct richness + diverse boundary operators), collapsing `55`-row clones (`rover_nav_0..54`, `delim_depth_0..54`, etc.) by `>94%` while keeping 100% of genuinely distinct human/repo `.vox` modules (`origin == "human"` only deduplicated on exact normalized code hash).
   - **Secondary Shingle Prune:** Within each synthetic category, rejects rows with normalized token 8-gram Jaccard `>= 0.70` against an already-accepted row (priority order: `human` > `humaneval_vox_training_eligible` > `mit_teacher_gapfill_v96` > `mit_teacher_rft_v94` > `dogfood_v5_think` > `v94_synth_exec` > `train_mixed_*`).

3. **Stage 3 — Model-Agnostic MIT/Apache-2.0 Teacher Gap-Fill (`distill_gaps.rs`):**
   - Strictly routes all LLM calls through `FacadeBackend` -> `vox_actor_runtime::llm::infer_with_retry` (`AGENTS.md §Model-Agnostic LLM Boundary`; zero vendor hostnames or vendor SDK imports, enforced by `vox-code-audit` `llm_provider_call`).
   - Resolves API credentials exclusively via `vox_secrets::resolve_secret` (Clavis SSOT).
   - Enforces open-weights permissive teacher provenance (`MIT` / `Apache-2.0` allowlist: `deepseek/*`, `kimi/*`, `qwen/*`, `mistral/*`, `glm/*`, `minimax/*`), recording `teacher_model`, `teacher_license`, `repair_attempts`, `cost_usd`, and `test_harness` on every row in `mens/data/mix_sources/mit_teacher_gapfill_v96.jsonl`.
   - Every gap-fill seed carries a multi-assertion `fn __vox_eval_harness() to str` plus a `wrong_stub` anti-tautology self-check (harness must pass reference/teacher solution AND fail `wrong_stub`, matching `self_verify_v2_tasks` in `v94_eval_corpus.rs` lines 86–127).
   - Targets genuine intelligence & construct gaps identified in `heldout_bench_v2` error funnels (multi-variant `type` ADTs + exhaustive `match`, stateful multi-function pipelines, string/parser state machines without parametric clones, `query`/`mutation` handlers, and `<think>` code-repair/trace reasoning).

4. **Stage 4 — Unified Verification, `< 0.40` Decontamination & `mens/config/mix.yaml` Wiring:**
   - **100% Execution/Compiler Verification:**
     - Every `vox_codegen` row with a `test_harness` or `@test` MUST pass `harness_oracle::verify_with_harness` (`pass_compile && anti_stub_pass && constraint_adherence && pass_exec == Some(true)`). Module-level rows without executable harnesses must pass `pass_compile && anti_stub_pass && constraint_adherence` + balanced-delimiter check (`synth::is_balanced`).
     - Every `<think>` Vox trace row MUST have its post-`</think>` final answer verified against in-process `Interpreter` execution of `main()`.
   - **Strict `< 0.40` Decontamination (`decontaminate.rs`):**
     - Computes normalized word 8-gram Jaccard **and** bench-in-candidate containment against both prompts/descriptions and reference answers/programs across all 6 held-out files:
       1. `mens/data/heldout_bench/manifest.json` (`52` v1 tasks)
       2. `mens/data/heldout_bench_v2/manifest.json` (`166` v2 tasks)
       3. `mens/data/heldout_bench_v2_canary/manifest.json` (`64` canary tasks)
       4. `mens/data/vox_think/reasoning.jsonl` (`128` items)
       5. `mens/data/gsm8k_think/reasoning.jsonl` (`128` items)
       6. `mens/data/math500_think/reasoning.jsonl` (`128` items)
     - Hard-drops any candidate row with `score >= 0.40` (stricter than legacy `0.50` `TEXT_LEAK_THRESHOLD`) and fails closed if final staged `target/dogfood_v7/train.jsonl` exhibits any row `>= 0.40` (except byte-verified legacy `reasoning_replay` rows explicitly audited at `< 0.40` in `v5_stats.json`).
   - **Unified `mens/config/mix.yaml` + `target/dogfood_v7/train.jsonl`:**
     - Materializes normalized, verified per-lane component files under `mens/data/v7_sources/` (e.g., `vox_codegen_verified_v7.jsonl`, `mit_teacher_gapfill_v96.jsonl`, `vox_think_verified_v7.jsonl`, `math_replay_v7.jsonl`, plus capped auxiliary `docs.jsonl` / `tooling_v7.jsonl`).
     - Updates `mens/config/mix.yaml` to reference these exact verified `v7` component sources with explicit `weight`, `max_lines`, `dedup: true`, `seed: 96`, keeping `output: target/dogfood/train_mixed.jsonl` so default `vox mens train`, `train_arm.rs` backup, and GUI `MensCorpusStudioPanel` all see `v7` as the single source of truth.
     - `vox-ml-cli mens corpus build-v7` runs `run_mix_with_options(&mix_yaml, Some(root), MixRunOptions { strict: true, write_report: true })`, applies deterministic seeded interleaving (`seed = 96`) so `<think>`, `vox_codegen`, and replay rows are evenly distributed across batches, writes `target/dogfood_v7/train.jsonl`, and writes BLAKE3-stamped reports to `target/dogfood_v7/v7_stats.json` and `contracts/reports/mens-corpus-v7-provenance.json`.

---

## 5. File-Disjoint Wave Plan (Concurrent with Live `4B` GPU vs. Post-`4B` GPU Ladder)

All tasks honor `[PARALLEL-SAFE]` (strictly disjoint `<files>` sets; CPU/network only; `CARGO_TARGET_DIR=target/v96_corpus_tools`) while `task-27614` (`4B`) owns the single Apple Silicon Metal GPU:

| Wave | Mode & GPU State | Owner / Scope | Exact Files Touched (Disjoint) |
|---|---|---|---|
| **Wave 1A** `[PARALLEL-SAFE]` | CPU-only while `4B` (`task-27614`) trains on Metal (`CARGO_TARGET_DIR=target/v96_corpus_tools`, `-j 4`) | Core `v7` library: ingest, AST α-skeleton dedup, in-process 16 MiB harness oracle, `< 0.40` 6-suite decontaminator + unit tests | `crates/vox-corpus/src/corpus/mod.rs`, `crates/vox-corpus/src/corpus/v7/{mod,ingest,structural_dedup,harness_oracle,decontaminate}.rs` |
| **Wave 1B** `[PARALLEL-SAFE]` | CPU + `vox_actor_runtime::llm` HTTP while `4B` trains on Metal | Gap-fill seed bank (with anti-tautology `wrong_stub` harnesses) + model-agnostic MIT/Apache-2.0 distillation module | `crates/vox-ml-cli/src/commands/corpus/distill_gaps.rs`, `crates/vox-ml-cli/src/commands/corpus/gapfill_seeds.rs` |
| **Wave 2** `[SEQUENTIAL]` | CPU + OpenRouter/Clavis while `4B` trains on Metal (`target/v96_corpus_tools`, `RAYON_NUM_THREADS=4`) | Wire `distill-gaps` & `build-v7` into `CorpusAction`, delegate `metrics::verify_completion_with_harness` to `vox-corpus`, update `mens/config/mix.yaml`, run `distill-gaps --apply` & `build-v7`, verify `target/dogfood_v7/train.jsonl` | `crates/vox-ml-cli/src/commands/corpus/{mod,build_v7}.rs`, `crates/vox-ml-cli/src/commands/mens/metrics.rs`, `mens/config/mix.yaml`, `mens/data/mix_sources/mit_teacher_gapfill_v96.jsonl`, `target/dogfood_v7/train.jsonl`, `contracts/reports/mens-corpus-v7-provenance.json` |
| **Wave 3** `[SEQUENTIAL — GPU BARRIER]` | Wait for `task-27614` (`4B` `v6`) to finish cleanly; single Metal process only | 1. Score finished `4B` (`v6`) on `heldout_bench`, `heldout_bench_v2_canary` (`64`), `heldout_bench_v2` (`166`), and 3×128 `<think>` McNemar collateral (`eval-gates-ladder.yaml`).<br>2. Rebuild `target/release/vox-ml-cli` (`--features gpu,mens-candle-metal`) now that Metal is idle.<br>3. Train & gate **`0.8B` `v7` canary** on `--data-dir target/dogfood_v7` (`--lora-exclude-lm-head`, `use_rslora=true`). | `mens/runs/qwen3.5-4b/*`, `mens/runs/qwen3.5-0.8b/*`, `target/canary_eval_v2/*` |
| **Wave 4** `[SEQUENTIAL — ADAPTIVE LADDER]` | Single Metal GPU process per rung | Execute **Adaptive Routing Gate** based on `4B` (`v6`) + `0.8B` (`v7` vs `v6` vs `v4`):<br>- **Branch A (Material `v7` lift on `0.8B` canary, e.g. `>= +2` tasks / `+3%` on `heldout_bench_v2` or fixes `2B`/`4B` failure mode, OR `4B` `v6` fails a blocking gate):** Retrain & gate small rungs (`2B`, `4B`) on `dogfood_v7` before advancing to `9B` -> `27B`.<br>- **Branch B (`4B` `v6` passes all blocking gates cleanly AND `0.8B` `v7` passes all gates within noise of `v6`):** Keep gated `2B`/`4B` `v6` checkpoints, advance directly to **`9B` (`dogfood_v7`) -> `27B` (`dogfood_v7`)** confirmation & gating. | `mens/runs/qwen3.5-{2b,4b,9b}/*`, `mens/runs/qwen3.8-27b/*`, `contracts/reports/mens-ladder-v96-upgrade.json` |
| **Wave 5** `[SEQUENTIAL — HF HUB v2 SYNC]` | Network / Clavis `HuggingFaceToken` after local gates pass | Stage & push public eval + `dogfood_v7` data bundles (`v2` tags), then sync gated ladder adapters, model cards, and `vox-mens-index` | `mens/runs/hub_datasets/*`, `mens/runs/hub_cards/*`, `docs/src/reference/mens-models.md` |

---

## 6. Hugging Face Dataset `v2` & Gated Model Sync Flow

All Hub operations go through `crates/vox-ml-cli/src/commands/mens/hub.rs` -> `vox_populi::mens::{hub_dataset, hub_sync}` using Clavis `SecretId::HuggingFaceToken` (`require_clavis_hf_token`) and BLAKE3 manifest digests (`vox_crypto::hash_fast_hex`):

1. **Public Eval Benchmark Bundle (`v2`, Answers Withheld):**
   - Stage sanitized prompt + runnable `__vox_eval_harness()` manifest (stripping `answer` solutions so held-out ground truth never leaks to public scrapers; validated by `hub_dataset::check_no_secrets_or_heldout_leak`):
     `./target/release/vox-ml-cli mens hub dataset --kind eval --slug vox-lang-bench --source <sanitized_heldout_v2.jsonl>::heldout_bench_v2_public.jsonl --push`
   - Publishes `<namespace>/vox-mens-eval-vox-lang-bench` with `dataset_manifest.json` and auto-increments immutable git tag (`next_version_tag` -> `v2`).
2. **Curated `dogfood_v7` Training Dataset Bundle (`v2`):**
   - Verifies zero secret tokens (`hf_`, `sk-`, `ghp_`, `AIza`, `-----BEGIN `) and zero `"training_eligible": false` rows (`crates/vox-populi/src/mens/hub_dataset.rs` lines 59–79):
     `./target/release/vox-ml-cli mens hub dataset --kind data --slug vox-lang --source target/dogfood_v7/train.jsonl::data/train.jsonl --source target/dogfood_v7/v7_stats.json::v7_stats.json --source contracts/reports/mens-corpus-v7-provenance.json::provenance.json --push`
   - Publishes `<namespace>/vox-mens-data-vox-lang` and tags `v2`.
3. **Gated Adapter, PEFT Export & Index Card Sync (`0.8B`, `2B`, `4B`, `9B`, `27B`):**
   - For each promoted rung directory `mens/runs/<rung>`, `vox_populi::mens::hub_sync::verify_publish_gates` (`crates/vox-populi/src/mens/hub_sync.rs` lines 159–268) verifies:
     - `collateral_damage_report.json` passes 3×128 paired McNemar (`gsm8k_think`, `math500_think`, `vox_think`, `alpha = 0.05` against pinned BLAKE3 slice hashes in `mens/config/eval-gates-ladder.yaml`).
     - `gate_receipt.json` matches current `eval-gates-ladder.yaml` BLAKE3 hash and `adapter_card.json`'s `adapter_sha256`.
   - Dry-run inspect first (`./target/release/vox-ml-cli mens hub sync --json`), then push gated sizes and refresh `<namespace>/vox-mens-index` (`./target/release/vox-ml-cli mens hub sync --push`), never passing `--force-ungated`.
