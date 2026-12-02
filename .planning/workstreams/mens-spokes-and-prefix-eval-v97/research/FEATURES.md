# Feature Research

**Domain:** Multi-Spoke QLoRA Fine-Tuning, Behavioral/Execution Spoke Gating & Hybrid Prefix-KV Eval Acceleration (`v9.7` / `mens-spokes-and-prefix-eval-v97`)
**Researched:** 2026-11-30
**Confidence:** HIGH

## Feature Landscape

Milestone `v9.6` (`mens-corpus-intelligence-balance-v96`) proved on the `vox-lang` ladder (`0.8B` `v4` through `27B` `v1`, `contracts/reports/mens-v96-ladder-summary.json`) that aggressive corpus hygiene (`3,933` -> `2,070` rows, `-47.37%` rows, `92%` synthetic clones pruned) plus `W-BFD (W=64)` sequence packing cuts training wall-clock by `56.49%` (`2.30x` faster) and Metal peak memory by up to `61.24%` (`27B` `28,492 MB` vs `73,503 MB`) while lifting `9B` `heldout_bench_v2` by `+10.24 pp` (`88/166 = 53.01%`) and `27B` to `136/166 = 81.93%`.

Milestone `v9.7` extends that proven recipe from a single-spoke (`vox-lang`) ladder into a **true multi-spoke MENS ecosystem** across four capability pillars:
1. **Pillar 1 — Eval Acceleration & Observability:** Hybrid Prefix-KV + DeltaNet state caching, additive latency/throughput telemetry, group-sequential collateral screening, and staged failure-funnel diagnostics across `eval-local`, `eval-reasoning*`, and `eval-spoke`.
2. **Pillar 2 — `rust` Authoring Spoke:** Deduplicating and decontaminating the raw `25,440`-row `rust` mix into a `W-BFD`-packed verified corpus, QLoRA training at `4B`/`9B`, and live `rust_bench` compile-and-test gating.
3. **Pillar 3 — Agentic `harness` Spokes:** Trajectory harvest, XML/JSON tool-call dialect unification, `4B`/`9B` + `FrogNano-4B`/`MiMo-9B` challenger training, and a live `72`-episode `agent_episodes` bake-off comparing mono `harness` vs decomposed `tool-selection` + `argument-generation`.
4. **Pillar 4 — Multi-Spoke Hub Release & Docs Parity:** Spoke-qualified Hugging Face Hub publishing, live `spoke_gates.json` enforcement, `vox-mens-index` multi-spoke schema expansion, MIT attribution compliance, and reference documentation parity.

---

### Table Stakes (Users Expect These)

Features operators and downstream Vox subsystems (`vox-orchestrator`, `vox mens serve`, `vox mens hub sync`) assume exist once MENS claims multi-spoke support. Missing any of these leaves a spoke unmeasurable, silently broken at runtime, or unshippable.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Hybrid Prefix-KV + Recurrent State Reuse in Local Eval (`inference.rs`)** | `eval_local.rs:221` already sorts prompts lexicographically claiming prefix-cache friendliness, yet `inference.rs:945` calls `model.empty_cache()` on every `generate()` call, recomputing `~1,100` static system-prompt tokens across `166` `heldout_bench_v2` items (`~182.6K` wasted prefill tokens at `n=1`, `~913K` at `n=5`) and `72` multi-turn `agent_episodes`. | HIGH | Must snapshot and clone both GQA KV tensors and `Qwen3.5`/`Qwen3.8` linear-attention (`short-conv` + recurrent DeltaNet) state at longest-common-prefix `token_ids[..lcp_len]` in `candle-metal` and `candle-cuda`, proven token-identical via a `sameness` gate without mutating `item_checkpoint.rs` keys. |
| **Additive Eval Timing & Throughput Telemetry (`eval-local`, `eval-reasoning*`, `eval-spoke`)** | `inference.rs:909-913` returns only `{"generated_text", "prompt_tokens"}`; `27B` collateral evaluations ran `>10h` with zero wall-clock, `tok/s`, or cache-hit visibility. | LOW | Add `completion_tokens`, `prefill_ms`, `decode_ms`, `total_ms`, `prefill_tok_s`, `decode_tok_s`, `stop_reason` (`"eos"` \| `"max_tokens"`), and `kv_prefix_cache_hit_tokens` to backend responses; separate `cached_items` from `generated_items` in report headers so `.ckpt.jsonl` resumes never skew latency percentiles (`p50`/`p95`). |
| **Staged Completion Failure Funnel (`eval_local.rs` + `metrics.rs`)** | Pass@1 alone hides whether failures come from `max_tokens` truncation, unclosed `<think>`, syntax errors, type errors, interpreter resource caps, or wrong runtime logic. | LOW | Aggregate mutually-exclusive funnel stages over `52`-task `heldout_bench` and `166`-task `heldout_bench_v2`: `no_code_rate`, `parse_fail_rate`, `typecheck_fail_rate`, `anti_stub_fail_rate`, `step_or_string_limit_rate` (`100K` steps / `depth 96` / `1 MiB` string cap), `assertion_fail_rate`, `pass_exec_rate`, `truncation_rate`, and `unclosed_think_rate`. |
| **`rust` Corpus Deduplication, `syn` Admission & Decontamination (`25,440` -> Curated Mix)** | `mens/data/train_mixed_rust.mix_report.json` shows `25,440` rows (`100%` from `rust_authoring.validated.jsonl`; all 4 other sources in `mix-rust.yaml` emit `0` rows) full of templated no-doc functions (`extract_rs.rs:355`), boilerplate getters, and `vox_rust_review` lane drift (`mix-rust.yaml:16` vs `domain-profiles.yaml:83`). | MEDIUM | Port `corpus::v7` hygiene to Rust: `verify_rust_item_admission` (`syn::parse_file` + `todo!`/`unimplemented!` rejection), token-budget tail check (`<=1,850` tokens for `seq_len=2048`), structural MinHash/FPS cluster capping (`25,440` -> `~3,500–6,000` distinct rows + reasoning replay), `W-BFD (W=64)` packing, and strict zero-leakage firewall against `rust_bench` (`training_eligible: false`) + 6 `v9.6` suites. |
| **Live `eval-spoke` Inference Wiring for `rust_bench` & `agent_episodes`** | Both `eval_spoke::run_rust_bench_suite` (`eval_spoke.rs:99`) and `eval_spoke::run_agent_suite` (`eval_spoke.rs:19`) are `#[allow(dead_code)]` library helpers tested only against static `oracle`/`never_call` stubs — no CLI subcommand or live `MlBackend` checkpointed model runner feeds them yet. | MEDIUM | Expose `vox-ml-cli mens eval-spoke --spoke <rust\|harness\|tool-selection\|argument-generation>` backed by `reasoning_eval::with_backend` + `ItemCheckpoint`, producing paired `(base, candidate)` `SuiteReport` JSONs (`suite_report.rust_bench.json`, `suite_report.agent_episodes.json`) and blocking `eval-gates-{rust,agents}.yaml` (`block: true`, `require_report: true`). |
| **XML `<function=...>` vs JSON `<tool_call>` Dialect Parity** | `Qwen3.5`/`Qwen3.8`/`MiMo-9B` natively emit `<tool_call><function=NAME><parameter=K>V</parameter></function></tool_call>`, whereas `tool_workflow_corpus.rs:208` trains JSON `<tool_call>\n{"name":...}\n</tool_call>`, `arca_replay.rs:233` emits `<|tool_call|>{"name":...,"args":...}<|tool_end|>`, `extract_gsd.rs:447` uses `"tool_name"`, `episode.rs:298` prompts for bare JSON, and `eval_local.rs:800` ignores XML tool calls. | MEDIUM | Standardize canonical training serialization (`<tool_call>` JSON or family-matched XML), align `episode::render_prompt` with trained format, bring `vox-eval::episode::parse_tool_call`, `vox-orchestrator-mcp` `salvage_tool_calls_from_text`, and `eval_local.rs` to 100% parser parity, and expand `salvage-cases.v1.jsonl` (`12` -> `20+` cases including typed XML parameters). |
| **Blocking `rust` (`4B`/`9B`) & `harness` (`4B`/`9B`) QLoRA Adapters + Collateral Proof** | `docs/src/reference/mens-models.md:57-59` publicly marks `rust`, `tool-selection`, and `argument-generation` as `"planned"`, and `domain-profiles.yaml` still points them at legacy `Qwen3-8B` (`strong_code_default` / `agentic_default`). | HIGH | Train `4B` (`Qwen/Qwen3.5-4B@851bf6e8`) and `9B` (`Qwen/Qwen3.5-9B@c2022362`) QLoRA adapters (`r=64, alpha=8` rsLoRA, `W-BFD`, `seq_len=2048`), requiring each promoted spoke to beat its pinned base on its functional gate (`rust_bench` or `72`-episode `agent_episodes`) AND pass `3x128` (`384`-item) reasoning collateral non-inferiority. |
| **Spoke-Qualified HF Hub Sync, `spoke_gates.json` & Docs Parity** | `hub-cards.yaml:13` hardcodes `default_spoke: vox-lang`, `hub_sync.rs:1827-1919` indexes repos strictly by `size` (pruning non-ladder `vox-mens-*` dirs), and `tut-getting-started.md:210` still links retired `0.6B`/`1.7B` repos. | MEDIUM | Stamp `spoke_id` and `data_slice_histogram` in `training_manifest.json` / `adapter_card.json`; emit multi-spoke `spoke_gates.json` (`vox_mens_spoke_gates_v1`) enforced by `domain_router.rs`; add spoke-qualified Hub slugs + backward-compatible `vox-mens-index` (`ladder_index.json`); sync `mens-models.md`, `tut-getting-started.md`, and `mens-training-data-contract.md`. |

---

### Differentiators (Competitive Advantage)

Features that set Vox MENS apart from generic LoRA training scripts or single-benchmark coding adapters, turning local Apple Silicon / desktop GPU runs into a self-verifying, statistically gated multi-spoke flywheel.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **72-Episode Behavioral Bake-Off: Mono `harness` vs Decomposed `tool-selection` + `argument-generation`** | Resolves architecture routing empirically (`domain-profiles.yaml:5-6`) instead of by folklore: tests whether one unified `harness` adapter outperforms a 2-adapter pipeline (`tool-selection` choosing the tool -> `argument-generation` filling schema-valid args) on both accuracy and 2x-turn latency/VRAM cost. | HIGH | Scored on `mens/data/agent_episodes/episodes.v1.jsonl` (`72` deterministic episodes = `6` behaviors x `12` items: `right_tool`, `schema_valid_args`, `consumes_results` with `${nonce}` injection, `recovers_from_error`, `stops_when_done`, `refuses_out_of_scope` in `read_only` mode against `11` locked `tool-catalog.v1.json` schemas) with paired McNemar (`alpha = 0.05`) + wall-clock/VRAM penalty accounting. |
| **Zero-Kernel-Port Challenger Bake-Off (`FrogNano-4B-2609` & `MiMo-V2.6-Distill-Qwen-9B`)** | Both `microsoft/FrogNano-4B-2609` (`@1844d060`, Apache-2.0, `61.5%` SWE-bench Verified via TaskPilot RL) and `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` (`@1f09ddcc`, MIT + attribution, `+25.3` AutomationBench / `+9.3` Toolathlon over `Qwen3.5-9B`) share the exact `qwen3_5_text` architecture (`gpu-specs.yaml:348-349`). | MEDIUM | Zero Rust/Metal/CUDA kernel changes required. Evaluates whether post-RL SWE/agentic pre-distillation gives a decisive jump on `agent_episodes` (`n=72`) and `rust_bench` over stock `Qwen3.5-4B`/`9B` before committing to Hub defaults, while enforcing MIT attribution (`NOTICE`) on any `MiMo` derivative. |
| **Group-Sequential Collateral Screening (`--sequential`) + Flywheel ROI Metrics** | Full `3x128` (`384`-item) paired reasoning evaluation costs `3.6h–6.2h` at `4B`/`9B`; `eval-gates-ladder.yaml` already defines O'Brien-Fleming-style sequential looks (`looks_fraction: [0.25, 0.5, 0.75, 1.0]`, `prefix_n: 32`, `look_alpha: [0.0005, 0.002, 0.005, 0.04795]`). | MEDIUM | Exposes `--sequential` in `reasoning_compare` / `eval_collateral_damage` for `~4x` faster inner-loop ablation screening (`3x32 = 96` items on Look 1) while retaining full `3x128` `fixed_n` for Hub release gates; emits `cycle_wall_secs`, `eval_share_of_cycle`, and `pass_gain_per_gpu_hour`. |
| **Expanded Power-Calibrated `rust_bench` (`12` -> `36–48` Isolated `cargo test --offline` Tasks)** | Current `mens/data/rust_bench/items.v1.jsonl` has only `12` basic `std` functions (`clamp_val`, `count_ascii_vowels`, `fibonacci_number`, etc.), which is too coarse (`1` item = `8.33 pp`) for paired McNemar significance (`alpha = 0.05`) when `Qwen3.5-4B/9B` bases already solve trivial `std` puzzles. | MEDIUM | Retain the `12` v1 anchor items + add `24–36` harder `std`-only ownership, iterator, trait, error-handling (`Result`/`Option`), state-machine, and parser tasks (`training_eligible: false`), verified by the 5-control matrix (`oracle` 100%, `todo_stub` 0%, `empty` 0%, `shuffled_reference` 0%, `forbidden_api` 100% static refusal). |
| **3-Axis Training Taxonomy (`backend` / `spoke` / `data_slice`)** | Eliminates the 4-way overload of `"lane"` across hardware (`candle-metal`), adapters (`rust`), mix slices (`vox_rust_authoring`), and retired aliases (`"Lane G"`), preventing silent 0-row filter drops like `rust_context` vs `vox_rust_authoring`. | LOW | Preserves `#[serde(alias = "lane")]` back-compat while stamping `spoke_id`, `backend`, `data_slice_histogram`, and `verification_histogram` into `training_manifest.json` so `hub_card` and `vox-mens-index` never guess spoke provenance. |

---

### Anti-Features (Commonly Requested, Often Problematic)

Features that look appealing for `v9.7` multi-spoke expansion but introduce severe engineering drag, invalid evaluation science, or license contamination.

| Feature | Why Requested | Why Problematic | Alternative |
|---------|---------------|-----------------|-------------|
| **Training on Raw Unfiltered `25,440`-Row `rust_source.jsonl`** | Already extracted on disk (`target/dogfood/rust_authoring.validated.jsonl`, `25,440` rows) and passes `mix-rust.yaml`. | `12.3x` larger than `dogfood_v7` (`2,070` rows): inflates `9B` training from `~13.4h` to `>120h` on Metal while overfitting trivial structs, boilerplate impls, and generic `"Implement the foo function"` prompts (`extract_rs.rs:355`), risking severe reasoning collateral damage. | Apply `v7`-style `syn` AST + MinHash/FPS cluster deduplication + doc-quality filtering down to `~3,500–6,000` high-density Rust + cross-domain Rust↔Vox + math/reasoning replay rows packed with `W-BFD`. |
| **Mutating `ItemCheckpoint` Hash Keys for Timing / Prefix-KV** | Tempting to embed `prefix_cache_enabled` or timing schema versions inside `checkpoint_inputs` (`eval_local.rs:396`, `item_checkpoint.rs`). | Invalidates hundreds of GPU-hours of existing `.ckpt.jsonl` generations across `0.8B`–`27B` from `v9.4`–`v9.6`. Prefix-KV caching is mathematically an execution optimization with identical logits, not a decode-protocol change. | Prove bit/token parity via a dedicated `sameness` test (`prefix_cached == uncached` greedy decode) and append timing fields strictly outside the checkpoint input hash, tracking `cached_items` vs `generated_items` separately. |
| **Sparse MoE or New Non-Qwen Kernel Ports (`Qwen3.6-35B-A3B`, `Granite-4.2`, `Gemma-4`) in `v9.7`** | `Granite-4.2` `aLoRA` and `35B-A3B` (`3B` active) promise fast multi-adapter serving. | Requires `1,000–2,500` LoC of new Metal/CUDA kernels (`vox-hf-layout` intentionally fails closed on MoE/Gemma4 today), while `Qwen3.8-27B`, `MiMo-9B`, and `FrogNano-4B` already run on `qwen3_5_text` with stronger SWE/agentic scores. | Run the entire `v9.7` spoke matrix on existing `qwen3_5_text` / `qwen3` kernels; defer `Granite-4.2` (`~200` LoC dense GQA + `aLoRA`) to `v9.8+` after dense `rust` and `harness` spokes pass gates. |
| **Fine-Tuning `rust` Spoke on Code Review (`vox_rust_review`) or `populi-meta` / `rocks` Spokes** | `mix-rust.yaml:16` still lists `vox_rust_review` and `rust_review_dpo.jsonl` (`0` rows); `domain-profiles.yaml` still lists `rocks`, `research`, `populi-meta`. | `domain-profiles.yaml:83` explicitly routes review tasks to the base model; training small QLoRA spokes on prose critiques or tiny static docs (`rocks`/`populi-meta`) degrades code syntax precision where RAG (`Qwen3-Embedding-0.6B` + `vox-search`) is strictly superior. | Drop `vox_rust_review` from `mix-rust.yaml`, mark `rocks`/`research`/`populi-meta` as explicit `mode: retrieval_only`, and keep `v9.7` QLoRA strictly on verifiable code/tool spokes (`vox-lang`, `rust`, `harness`). |
| **Non-Commercial or Gated Tool-Use Base Models (`xLAM-2`, `Hammer2.1`, `Nemotron-Orchestrator-8B`)** | Top public BFCL leaderboards for function calling. | `CC-BY-NC` or NVIDIA R&D-only licenses poison Apache-2.0 / MIT redistribution on Hugging Face (`brbrainerd/vox-mens-*`). | Restrict base weights strictly to `Apache-2.0` (`Qwen3.5-4B/9B`, `FrogNano-4B-2609`, `Qwen3Guard-0.6B`) and `MIT` (`MiMo-V2.6-Distill-Qwen-9B` with `attribution_required: true`). |
| **Shipping Both Mono `harness` and Decomposed Spokes Unconditionally** | Both configurations already exist in `domain-profiles.yaml` and `mens/config/mix-*.yaml`. | Decomposed routing (`tool-selection` + `argument-generation`) doubles model passes per tool call and complicates `domain_router.rs` slot residency if it does not beat mono `harness` on `agent_episodes`. | Gate promotion on the `72`-episode bake-off: promote decomposed spokes ONLY if chained `tool-selection -> argument-generation` statistically beats mono `harness` (`+>=3 pp` pass rate within latency/VRAM budget); otherwise ship the winning topology and archive the loser cleanly. |

---

### Capability Pillar Breakdown & Concrete Metrics

#### Pillar 1: Hybrid Prefix-KV Eval Acceleration, Timing Telemetry & Failure Funnel
- **Surface:** `crates/vox-plugin-mens-candle-{metal,cuda}/src/inference.rs`, `crates/vox-ml-cli/src/commands/mens/{eval_local.rs,eval_spoke.rs,reasoning_eval.rs,reasoning_compare.rs,metrics.rs}`.
- **Concrete Metrics & Targets:**
  - Eliminate `165/166` redundant system-prompt prefill passes on `heldout_bench_v2` (`~181.5K` tokens saved at `n=1`; `~911.9K` saved at `n=5`) and reuse shared catalog/system prefixes across `72` `agent_episodes` (`11` tool schemas = `~650–900` prefix tokens per turn).
  - `100%` greedy token parity (`0` token divergences across `32`-item sameness test covering both GQA KV cache and linear-attention `short-conv` + DeltaNet recurrent state).
  - `0` invalidated `.ckpt.jsonl` entries from `v9.6` (`checkpoint_inputs` BLAKE3 digest unchanged).
  - Group-sequential collateral look-1 screening (`3x32 = 96` items vs `3x128 = 384` items) cuts inner-loop collateral check wall-clock by `~75%` (`~4x` speedup).
  - `7`-bucket mutually exclusive failure funnel (`no_code`, `parse_fail`, `typecheck_fail`, `anti_stub_fail`, `step_or_string_limit`, `assertion_fail`, `pass_exec`) summing to `1.0000` (`166/166` tasks).

#### Pillar 2: `rust` Spoke Corpus Hygiene, `4B`/`9B` Training & `rust_bench` Gate
- **Surface:** `crates/vox-corpus/src/corpus/{extract_rs.rs,rust_bench.rs,v7/}`, `mens/config/{mix-rust.yaml,eval-gates-rust.yaml,domain-profiles.yaml}`, `mens/data/rust_bench/items.v1.jsonl`, `eval_spoke.rs`.
- **Concrete Metrics & Targets:**
  - Raw `25,440` rows (`mens/data/train_mixed_rust.mix_report.json`) curated via `syn::parse_file` + stub filter + MinHash/FPS cluster cap + `<=1,850`-token tail guard down to `~3,500–6,000` verified Rust authoring + cross-domain Rust↔Vox + `~15–20%` reasoning replay rows (`0` contaminated hits against `rust_bench` + 6 held-out suites; `optional: false` primary source; `vox_rust_review` removed).
  - Packed with `W-BFD (W=64)` at `seq_len=2048`, `r=64, alpha=8` rsLoRA (`lr=3.0e-5` on `9B`, `lr=5.0e-5` on `4B`), keeping `4B` `<43 GB` and `9B` `<48 GB` Metal peak.
  - `rust_bench` expanded from `12` to `36–48` `std`-only offline `cargo test` items (`training_eligible: false`), passing all `5` control policies (`oracle = 1.0`, `todo_stub = 0.0`, `empty = 0.0`, `shuffled_reference = 0.0`, `forbidden_api = 1.0` refused) and blocking promotion (`block: true`, `require_report: true`) on candidate > base + `3x128` collateral pass.

#### Pillar 3: `harness` Mono vs Decomposed Trajectory Harvest, XML/JSON Parity, Challenger Training & 72-Episode Bake-Off
- **Surface:** `crates/vox-corpus/src/{tool_workflow_corpus.rs,arca_replay.rs,corpus/extract_gsd.rs}`, `crates/vox-eval/src/episode.rs`, `mens/data/agent_episodes/{episodes.v1.jsonl,salvage-cases.v1.jsonl,tool-catalog.v1.json}`, `mens/config/{mix-harness.yaml,mix-tool-selection.yaml,mix-argument-generation.yaml,eval-gates-agents.yaml,domain-profiles.yaml}`, `eval_spoke.rs`.
- **Concrete Metrics & Targets:**
  - Upgrade current small synthetic/prose sources (`252` `tool_selection_synth`, `260` `argument_generation_synth`, `903` `gsd_workflows`, `126` `agent_traces`) into `~2,000–4,000` secret-redacted, shell-safe (`classify_shell_safety_floor`), schema-validated single- and multi-turn trajectories (`right_tool`, `schema_valid_args`, `consumes_results`, `recovers_from_error`, `stops_when_done`, `refuses_out_of_scope`) + `~15–20%` reasoning replay, with `0` 4-gram / tool-name leaks against `episodes.v1.jsonl` (`72` items).
  - `100%` parser parity (`20+/20+` `salvage-cases` across JSON `<tool_call>`, bare/fenced JSON, OpenAI `function`, and Qwen3.5/MiMo `<function=NAME><parameter=K>V</parameter></function>` XML) between `vox-eval::episode::parse_tool_call`, `vox-orchestrator-mcp`, and `eval_local.rs`.
  - Controlled bake-off across `4B` (`Qwen3.5-4B` vs `FrogNano-4B-2609`) and `9B` (`Qwen3.5-9B` vs `MiMo-V2.6-Distill-Qwen-9B`) and topology (`harness` mono vs `tool-selection` + `argument-generation` decomposed) on all `72` `episodes.v1.jsonl` items (`6` groups x `12` episodes), requiring `min_pass_rate >= 0.65` (upgraded from `0.50` smoke floor), `min_group_pass_rate >= 0.50`, paired McNemar superiority over base (`alpha = 0.05`), and `3x128` collateral pass.

#### Pillar 4: Multi-Spoke Hugging Face Hub Release, `spoke_gates.json`, `vox-mens-index` & Docs Parity
- **Surface:** `crates/vox-populi/src/mens/{hub_sync.rs,hub_repo.rs,gate_policy.rs,tensor/domain_router.rs,hub_card/}`, `mens/config/hub-cards.yaml`, `docs/src/{reference/mens-models.md,reference/mens-training-data-contract.md,tutorials/tut-getting-started.md}`.
- **Concrete Metrics & Targets:**
  - Expand `brbrainerd` HF collection beyond the `9` `v9.6` items to publish gate-passed `rust` (`4B`, `9B`) and winning `harness` (`4B`, `9B`) spoke repos + public curated training/eval datasets (with held-out answers withheld on `rust_bench` and `agent_episodes`).
  - `100%` schema validation (`vox_mens_spoke_gates_v1`) on staged `spoke_gates.json` for every run; `domain_router.rs` (`SpokeGateChecker`) refuses un-gated or failed adapters at runtime.
  - `vox-mens-index` (`ladder_index.json`) preserves `sizes[]` for `vox-mens-playground` (`RUNNING` Space compatibility) while adding `spokes[]` matrix across `(spoke, size, base_pin, repo_id, gate_status, suite_scores, license)`.
  - `0` doc-lint errors (`vox-doc-pipeline --lint-only`) across updated reference/tutorial docs.

---

## Feature Dependencies

```
[3-Axis Config & Manifest Schema (spoke_id / backend / data_slice)]
    ├──requires──> [domain-profiles.yaml & mix-*.yaml Cleanup]
    └──enables───> [Spoke-Aware Hub Sync, spoke_gates.json & vox-mens-index]
                       └──enables──> [Docs Parity (mens-models.md, tut-getting-started.md)]

[Hybrid Prefix-KV + DeltaNet Cache (inference.rs)] ──┐
[Additive Timing Telemetry & Failure Funnel]        ├──accelerates──> [Live eval-spoke CLI & Checkpointed Runners]
[Group-Sequential Collateral Mode (--sequential)] ──┘                      │
                                                                           ├──gates──> [rust Spoke Training (4B / 9B)]
                                                                           │               └──requires──> [rust Corpus Dedup, Decontam & Expanded rust_bench]
                                                                           │
                                                                           └──gates──> [harness Mono vs Decomposed + FrogNano/MiMo Bake-Off]
                                                                                           └──requires──> [XML/JSON Tool-Call Dialect Parity]
                                                                                           └──requires──> [Multi-Turn Trajectory Harvest & 72-Ep Firewall]

[Mono harness Adapter] ──conflicts (at default router slot)──> [Decomposed tool-selection + argument-generation Pipeline]
```

### Dependency Notes

- **Live `eval-spoke` & Spoke Training require Hybrid Prefix-KV + Timing Telemetry first:** Training `4B`/`9B` across `rust`, `harness` mono, `tool-selection`, `argument-generation`, plus `FrogNano-4B` and `MiMo-9B` challengers entails `6–10` full adapter evals (`heldout`/`suite` + `3x128` collateral). Landing prefix-KV reuse, `--sequential` collateral screening, and timing telemetry in Phase 1 cuts downstream GPU evaluation hours by `50–75%` and makes mono-vs-decomposed latency comparisons exact.
- **`harness` Bake-Off requires XML/JSON Tool-Call Dialect Parity before Corpus Harvest:** Training a `Qwen3.5` or `MiMo-9B` spoke on `<|tool_call|>` (`arca_replay.rs`) or `"tool_name"` (`extract_gsd.rs`) while `episode.rs` prompts for `{"name","arguments"}` or native templates expect `<function=...>` confounds training quality with parser mismatches. Dialect unification must precede corpus emission.
- **Multi-Spoke Hub Sync requires `spoke_id` in `training_manifest.json` and Spoke-Aware Slugs:** Today `hub_sync.rs:1908-1919` deletes `vox-mens-*` directories not in `active_slugs` (keyed only by `SIZES`). Upgrading `hub_sync` and `spoke_gates.json` before `vox mens hub sync --push` prevents clobbering the `5` live `v9.6` `vox-lang` repositories.
- **Mono `harness` conflicts with Decomposed `tool-selection` + `argument-generation` as the active default:** Both solve MCP tool invocation; `domain_router.rs` must route live agent tool turns to the single bake-off winner per hardware tier rather than loading conflicting adapters simultaneously.

---

## MVP Definition

### Launch With (`v9.7` Core Scope)

Minimum viable feature set required to validate fast prefix-cached evaluation, ship verified `rust` and `harness` spokes, and publish them cleanly to Hugging Face:

- [ ] **Hybrid Prefix-KV + DeltaNet Eval Cache & Sameness Gate (`candle-metal` + `candle-cuda`)** — eliminates per-item `empty_cache()` system-prompt recomputation with proven greedy token identity and untouched `.ckpt.jsonl` hashes.
- [ ] **Additive Eval Timing Telemetry, `--sequential` Collateral Screening & 7-Stage Failure Funnel** — instruments `inference.rs`, `eval-local`, `eval-reasoning*`, and `eval-spoke` with `prefill_ms`, `decode_tok_s`, `kv_prefix_cache_hit_tokens`, `cached_items` separation, and completion death-stage breakdowns.
- [ ] **3-Axis Lane/Spoke Config Hygiene (`domain-profiles.yaml`, `mix-*.yaml`, `training_manifest.json`)** — stamps `spoke_id`, `backend`, and `data_slice_histogram` into run artifacts; removes `vox_rust_review` and `"Lane G"` drift.
- [ ] **Curated `rust` Corpus (`25,440` -> `~3.5K–6K` `W-BFD` Mix) + Expanded `rust_bench` (`36–48` Items) + `4B`/`9B` `rust` Spokes** — `syn` + MinHash/FPS deduplicated, decontaminated Rust mix, live `eval-spoke --spoke rust` runner, and gate-passed `Qwen3.5-4B` & `Qwen3.5-9B` `rust` adapters.
- [ ] **XML/JSON Tool-Call Dialect Parity + Verified Multi-Turn `harness` Corpus (`~2K–4K` Rows)** — unified `<tool_call>` / `<function=...>` serialization and parser parity (`20+` `salvage-cases`), secret-redacted + safety-floored trajectories, zero `72`-episode leakage.
- [ ] **Live `72`-Episode `eval-spoke` Bake-Off: Mono `harness` vs Decomposed (`tool-selection` + `argument-generation`) across `Qwen3.5-4B/9B` & `FrogNano-4B`/`MiMo-9B`** — empirical selection and blocking gate (`eval-gates-agents.yaml` `block: true`) with `3x128` collateral proof.
- [ ] **Multi-Spoke HF Hub Release, `spoke_gates.json` Enforcement, `vox-mens-index` v2 & Docs Parity** — publishes gate-passed `rust` and winning `harness` spokes + withheld-answer benchmarks without breaking `vox-mens-playground`, enforces `spoke_gates.json` in `domain_router.rs`, and updates `mens-models.md` / `tut-getting-started.md`.

### Add After Validation (`v9.7.x` Fast-Follows)

Features to layer on once core `rust` and `harness` spokes are gate-passed and live telemetry is flowing:

- [ ] **Compiler-in-the-Loop Multi-Turn Repair Eval (`eval-local --repair-turns 2`)** — Trigger: once single-turn failure funnel baselines are recorded, measure `pass@1+repair1` and `time_to_first_valid_vox_ms` by feeding `vox check` / `rustc` diagnostics back for 1–2 turns.
- [ ] **`Qwen/Qwen3Guard-Gen-0.6B` Pre-Tool Safety & Loop-Judge Spoke** — Trigger: if live `agent_episodes` `refuses_out_of_scope` (`ro_01..12`) or `stops_when_done` (`sw_01..12`) lags on `4B` adapters, deploy `Qwen3Guard-Gen-0.6B` (`qwen3` arch, Apache-2.0) as a lightweight pre-execution classifier.
- [ ] **`Qwen/Qwen3-Embedding-0.6B` Neural Tool & Skill Retrieval (`hub.embedder`)** — Trigger: when `tool-catalog` scales from `11` default tools to full `50+` MCP + `SKILL.md` workspace discovery, wire neural bi-encoder retrieval to bound prompt catalog prefix length.
- [ ] **`FrogNano-4B` / `MiMo-9B` Cross-Pollination to `rust` Spoke** — Trigger: if `FrogNano-4B` or `MiMo-9B` beats `Qwen3.5-4B/9B` by `>=5 pp` on `agent_episodes` with clean collateral, test the winning challenger base on `rust_bench` as well.

### Future Consideration (`v9.8+`)

Features deliberately deferred until dense multi-spoke operations are stable in production:

- [ ] **`ibm-granite/granite-4.2-8b` + `aLoRA` Intrinsic Multi-Spoke KV Sharing** — Defer until `vox-lang`, `rust`, and `harness` spokes are all active in `vox mens serve` and adapter-switching latency over a shared conversation KV cache becomes the measured bottleneck (`~150–250` LoC new dense GQA kernel).
- [ ] **GRPO / Online Execution RL (`cargo_build` & `episode` Reward Hooks)** — Defer until SFT + RFT + DPO plateaus on `rust_bench` and `agent_episodes`; `domain-profiles.yaml:76` declares `reward_hook: "cargo_build"` but online RL requires `4–8x` rollouts per step.
- [ ] **Browser / WebGPU `0.8B` / `0.6B` Harness Micro-Spoke** — Defer until `4B`/`9B` desktop spokes prove high multi-turn reliability; sub-`2B` models lack capacity for multi-schema JSON/XML argument synthesis (`BFCL-V4 25.3` on `0.8B`).

---

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| **1.1 Hybrid Prefix-KV + DeltaNet State Cache (`inference.rs` + sameness gate)** | HIGH | HIGH | **P1** |
| **1.2 Additive Eval Timing Telemetry & 7-Stage Failure Funnel (`eval-local`, `eval-reasoning*`, `eval-spoke`)** | HIGH | LOW | **P1** |
| **1.3 Group-Sequential Collateral Screening (`--sequential` Look 1..4)** | HIGH | LOW | **P1** |
| **2.1 `rust` Corpus Dedup (`25,440` -> `~3.5K–6K`), Decontam & `mix-rust.yaml` Cleanup** | HIGH | MEDIUM | **P1** |
| **2.2 Live `eval-spoke --spoke rust` + Power-Expanded `rust_bench` (`36–48` items) + `4B`/`9B` Training** | HIGH | MEDIUM | **P1** |
| **3.1 XML/JSON Tool-Call Dialect Unification & `salvage-cases` (`20+`) Parity** | HIGH | MEDIUM | **P1** |
| **3.2 Multi-Turn `harness` Trajectory Harvest (`~2K–4K` rows) + 72-Episode Leakage Firewall** | HIGH | MEDIUM | **P1** |
| **3.3 Live `72`-Episode `eval-spoke` Bake-Off (Mono vs Decomposed; `Qwen3.5-4B/9B` + `FrogNano-4B`/`MiMo-9B`)** | HIGH | HIGH | **P1** |
| **4.1 Spoke-Aware `hub_sync`, `spoke_gates.json` Runtime Gate, `vox-mens-index` v2 & Docs Parity** | HIGH | MEDIUM | **P1** |
| **5.1 Compiler-in-the-Loop Multi-Turn Repair Eval (`--repair-turns 2`)** | MEDIUM | MEDIUM | **P2** |
| **5.2 `Qwen3Guard-Gen-0.6B` Safety Judge & `Qwen3-Embedding-0.6B` Tool Retriever** | MEDIUM | MEDIUM | **P2** |
| **6.1 `Granite-4.2-8B` `aLoRA` Kernel Port & Online GRPO `cargo_build` RL** | MEDIUM | HIGH | **P3** |

**Priority key:**
- **P1:** Must have for `v9.7` milestone completion and Hub release
- **P2:** High-leverage `v9.7.x` follow-on once P1 metrics are captured
- **P3:** Future milestone (`v9.8+`), architectural expansion

---

## Competitor Feature Analysis

| Feature | Generic LoRA Suites (`Axolotl` / `Unsloth` / `LLaMA-Factory`) | Single-Task Function-Calling Models (`xLAM-2`, `Hammer2.1`, `Gorilla`) | Our Approach (`Vox MENS v9.7`) |
|---------|---------------------------------------------------------------|------------------------------------------------------------------------|--------------------------------|
| **Hybrid Linear + Full Attention Prefix Caching in Eval** | Relies on external `vLLM` / `SGLang` Python servers; often breaks or disables prefix caching on quantized QLoRA adapters prior to weight merge. | Python `vLLM` serving of merged FP16 checkpoints only. | Native Rust `candle-metal` / `candle-cuda` NF4-base + FP32-LoRA serving (`ADAPTER_SERVING` exact training match) with snapshot/restore of both GQA KV cache and `Qwen3.5` DeltaNet recurrent + `short-conv` states. |
| **Rust Spoke Corpus & Evaluation** | Raw GitHub/crate scraping with perplexity or `HumanEval-Rust` string/snippet eval; frequent benchmark leakage. | Not targeted (JSON API calling only). | `syn::parse_file` + anti-stub admission, logarithmic FPS structural dedup (`25,440` -> `~4K` rows), `W-BFD` packing, offline sandboxed `cargo test` (`rust_bench`) with 5-control matrix + static forbidden-API refusal. |
| **Agent Tool-Calling Architecture & Scoring** | Static single-turn AST/JSON match (`BFCL` static splits); assumes one monolithic adapter. | Strong single-turn accuracy, but `CC-BY-NC` licensed (`xLAM-2`, `Hammer2.1`) and blind to Vox MCP schemas or `read_only` permission modes. | Apache-2.0 / MIT only (`Qwen3.5`, `FrogNano-4B`, `MiMo-9B`); empirical `72`-episode stateful world bake-off (`consumes_results` nonces, `recovers_from_error`, `refuses_out_of_scope`) pitting mono `harness` against decomposed `tool-selection` + `argument-generation`. |
| **Forgetting / Collateral Damage Control** | Rarely measured; fine-tuned coding/tool adapters silently lose `15–40 pp` on math and `<think>` reasoning. | Catastrophic prose/reasoning collapse common on `<=8B` function-only SFT checkpoints. | Stationary hybrid `<think>` + task interleaving (`15–25%` symbolic/reasoning replay) gated by paired McNemar non-inferiority across `3x128` (`gsm8k_think`, `math500_think`, `vox_think`) with fast group-sequential inner looks. |
| **Release Provenance & Routing Safety** | Hand-written Hugging Face model cards; stale numbers; manual adapter selection. | Static model cards; no machine-readable per-spoke gate contract. | Compile-time-validated Hub cards generated from run artifacts, cryptographic `spoke_gates.json` (`vox_mens_spoke_gates_v1`) enforced live by `domain_router.rs`, and unified `vox-mens-index` + live Playground Space. |

---

## Sources

- **In-Repo Architecture & Empirical Reports (Primary Ground Truth):**
  - `docs/src/architecture/mens-eval-flywheel-and-lanes-claude-handoff-2026-11-20.md` — Post-Phase `550` flywheel blind spots, `empty_cache()` prefix bug, 3-axis lane resolution, challenger base rationale (`MiMo-V2.6-Distill-Qwen-9B`, `FrogNano-4B-2609`), and failure-funnel design.
  - `contracts/reports/mens-v96-ladder-summary.json` — Verified `v9.6` 5-rung `vox-lang` ladder baselines, `dogfood_v7` (`2,070` rows, `-47.37%` dedup, `W-BFD` `2.30x` training speedup, `-61.24%` `27B` peak MB), and live Hugging Face collection state (`9` items).
  - `mens/config/domain-profiles.yaml`, `mens/config/gpu-specs.yaml`, `mens/config/hub-cards.yaml` — Domain spoke profiles, pinned HF commit SHAs, VRAM floors, and license classes.
  - `mens/data/train_mixed_rust.mix_report.json` & `mens/config/mix-rust.yaml` — Verified `25,440`-row single-source imbalance and `vox_rust_review` lane drift.
  - `mens/data/agent_episodes/{README.md,episodes.v1.jsonl,salvage-cases.v1.jsonl,tool-catalog.v1.json}` & `mens/config/eval-gates-agents.yaml` — `72`-episode (`6 x 12`) behavioral harness benchmark and `12` tool-call salvage test cases.
  - `mens/data/rust_bench/{README.md,items.v1.jsonl}` & `mens/config/eval-gates-rust.yaml` — `12`-item `std`-only offline `cargo test` benchmark and 5-policy control matrix.
- **Inspected Implementation Surfaces:**
  - `crates/vox-plugin-mens-candle-metal/src/inference.rs` (`lines 895–989`) — `empty_cache()` reset per generation and minimal `{"generated_text", "prompt_tokens"}` response.
  - `crates/vox-ml-cli/src/commands/mens/{eval_local.rs,eval_spoke.rs,reasoning_eval.rs,reasoning_compare.rs,metrics.rs}` — Unbiased Chen et al. (2021) `pass@k`, `ItemCheckpoint` resume semantics, JSON-only `extract_tool_call_json`, and `#[allow(dead_code)]` spoke suite runners.
  - `crates/vox-corpus/src/{tool_workflow_corpus.rs,arca_replay.rs,corpus/extract_rs.rs,corpus/extract_gsd.rs,corpus/v7/mod.rs}` — 4-way tool-call envelope drift, `syn::parse_file` Rust admission, and `v7` structural deduplication + 6-suite decontamination firewall.
  - `crates/vox-populi/src/mens/{hub_sync.rs,hub_card/facts.rs,tensor/domain_router.rs}` & `docs/src/reference/mens-models.md` — `spoke_gates.json` staging, size-only index assumptions, and documentation state.

---
*Feature research for: Vox MENS Multi-Spoke QLoRA Training, Live Spoke Gates & Hybrid Prefix-KV Eval Acceleration (`v9.7`)*
*Researched: 2026-11-30*
