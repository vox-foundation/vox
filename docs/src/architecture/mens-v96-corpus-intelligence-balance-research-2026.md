---
title: "MENS v9.6 Corpus Deduplication, Intelligence Gap-Fill & Adaptive Ladder Research (2026)"
description: "Empirical root-cause audit of dogfood_v4/v5/v6 and architecture for zero-new-dep AST structural deduplication, construct/repair recovery, <think>-to-code bridging, 8-gram containment decontamination, and intelligence-vs-speed ladder routing."
category: "Architecture SSOTs"
status: "research"
topic: "mens-training"
domain: "ml"
authorship: "llm-assisted"
authorship_model: "google-deepmind-agent"
training_eligible: false
---

# MENS v9.6 Corpus Deduplication, Intelligence Gap-Fill & Adaptive Ladder Research (2026)

<!-- kb:summary -->
Empirical inspection of `target/dogfood_v6/train.jsonl` (`3,933` rows, `3.83 MB`) showed `2,109` (`53.6%`) parametric template clones from ~15 synthetic skeletons alongside severe starvation of `error_correction` (`304 -> 6`), `test` (`123 -> 17`), `workflow` (`10 -> 2`), and `action` (`0`). Milestone `v9.6` introduces a zero-new-dependency dual-stream Vox lexical deduplicator (`xxh3_128` positional alpha-renaming plus `16x4` Tabulation MinHash LSH and Farthest-Point Sampling), restores multi-construct and compiler-repair coverage, adds `<think> -> .vox` bridge rows into `target/dogfood_v7/train.jsonl` (`~2,200` unique rows), hardens `eval-gate` to 8-gram containment across all six held-out suites, and routes small-rung retraining versus `9B`/`27B` confirmation using full `166`-task `heldout_bench_v2` paired evidence.
<!-- /kb:summary -->

Builds on [larger-local-training-candidates-research-2026-11](larger-local-training-candidates-research-2026-11.md) and [mens-models](../reference/mens-models.md). Detailed milestone working notes live under `.planning/workstreams/mens-corpus-intelligence-balance-v96/research/`.

## 1. Empirical Root-Cause Audit (`dogfood_v4` vs `v5` vs `v6`)

| Metric / Slice | `dogfood_v4` | `dogfood_v5` | `dogfood_v6` | Diagnosis |
|---|---:|---:|---:|---|
| Total rows / bytes | `1,902` (`1.33 MB`) | `2,249` (`2.23 MB`) | `3,933` (`3.83 MB`) | `2.87x` character volume inflated training steps (`437 -> 926`) |
| Parametric synth clones | `0` | `0` | `2,109` (`53.6%`) | `state_machine` `220` rows from `3` skeletons (`73x`); `endpoint_handler` `225` from `8` (`28x`); `string_parsing` `218` from `9` (`24x`) |
| `error_correction` rows | `304` | `304` | `6` | `-98%` drop due to standalone `code_only` filter in `v94_eval_corpus.rs` |
| `test` / `query` / `mutation` / `workflow` | `123 / 46 / 43 / 10` | `123 / 46 / 43 / 10` | `17 / 12 / 12 / 2` | Starved non-`fn` declarations; `2B` dipped `80.8% -> 75.0%` on `heldout_bench` |
| `<think>` rows | `248` (`~178` chars) | `595` (`~1,677` chars) | `595` (`0` codegen) | `0` `<think> -> executable .vox` bridge rows; p95 tail-truncated at `seq_len=1024` |

## 2. Zero-New-Dependency Structural Deduplication & Packing

1. **Dual-Stream Vox Lexical Canonicalizer (`crates/vox-corpus`):**
   - Uses `vox_compiler::lexer::lex` + `xxhash-rust` (`xxh3_128`, `xxh3_64`) with **zero** new Cargo or `crate-edges` dependencies.
   - **Stream A (Type-1/Type-2 exact skeleton):** Positional $\alpha$-renaming (`$id_0..$id_k`, `$ty_0..$ty_k`) and literal generalization (`$INT`, `$FLOAT`, `$STR`), preserving Vox keywords, `@` decorators, and stdlib/built-in identifiers.
   - **Stream B (Type-3 `k=5` shingles):** Role-erased `16x4` Tabulation MinHash LSH + exact two-pointer sorted-slice Jaccard (`>= 0.72`) against cluster medoids, selecting `K_max = min(4, 1 + floor(log2(|C|)))` synthetic representatives via Greedy Farthest-Point Sampling (`2,109 -> ~225` rows).
   - **Mode-aware keys:** `error_correction` keys include compiler error-code signature + repaired AST; `<think>` rows deduplicate strictly on prompt `.vox` AST so reasoning boilerplate never merges distinct programs; human/repo/replay tiers remain uncapped.
2. **Packing & Context-Length Safety:**
   - Windowed Best-Fit Decreasing (`W-BFD`, `W = 64`) replaces online Next-Fit bin packing, accompanied by a preflight truncation check ensuring `0` rows lose `</think>` or closing `}`.
   - `0.8B`–`9B` fit `seq_len = 2048` comfortably inside Metal working memory; `27B` stays below the `115.4 GB` Metal spill cliff (`seq_len = 1024` with chunked `lm_head` and bounded `<= 450`-token `<think>` traces).

## 3. Target `dogfood_v7` Composition (`~2,200` Unique Verified Rows)

- **Direct `code_only` (`1,700` rows, `77.3%`) + `<think>` (`500` rows, `22.7%`):**
  - `200` `<think> -> executable .vox` bridge rows (`<= 384` reasoning tokens)
  - `130` unique-program Vox execution/invariant `<think>` traces
  - `170` hash-disjoint math/symbolic `<think>` replay rows (preserving `gsm8k_think` / `math500_think` McNemar margins)
- **Construct & Intelligence Quotas (`1` unique problem per row):**
  - Core & algorithmic (`820`): `function_idioms` (`210`), `algorithm` (`190`), `data_structures` (`150`), `string_parsing` (`150`), `matrix_grid` (`120`), distilled through `vox_actor_runtime::llm` (MIT/Apache-2.0 allowlist) and gated 100% by in-process `vox_compiler::eval::Interpreter` (`wrong_stub` anti-tautology verified).
  - ADTs & FSMs (`350`): `adt_match` (`170`), `state_machine` (`180` split across ADT-`match` reducers and `state_machine` blocks).
  - First-class Vox constructs (`450`): `endpoint_handler` (`140`: `query`/`mutation`/`action`/`routes`), `workflow_actor_mcp` (`110`), `ui_fullstack` (`100`: `component`/`page`/`table`), `multi_construct_file` (`100`).
  - Repair & idiom Q&A (`280`): `200` real `vox check` diagnostic -> repaired `.vox` rows + `80` compiling idiom Q&A rows.

## 4. 6-Suite Containment Firewall & Adaptive Ladder Routing

- **Contamination Firewall:** `eval-gate` resolves the active `training_manifest.json` `train_file` and enforces **8-gram containment (`< 0.50` blocking, `< 0.35` 5-gram synthesis filter)** on both `post-</think>` code and full completions across `heldout_bench` (`52`), `heldout_bench_v2` (`166`), `heldout_bench_v2_canary` (`64`), `vox_think` (`128`), `gsm8k_think` (`128`), and `math500_think` (`128`).
- **Adaptive Decision Rule (Evaluated After `4B` `v6` Finishes):**
  - Pilot `dogfood_v7` on `0.8B` (and `2B` tiebreaker if needed) across all **`166` `heldout_bench_v2` tasks**, `52` `heldout_bench` tasks, and `3x128` `<think>` McNemar slices:
    1. **Branch A — Intelligence Gain:** Hard floors pass (`heldout_bench >= 80.8%`, `action`+`workflow` pass, 3×128 McNemar `alpha=0.05` pass) **and** full `166`-item `heldout_bench_v2` lifts meaningfully (`>= +3.0 pp` / `>= +5` net tasks unblocking `state_machine` & `string_parsing`, or exact McNemar `p <= 0.05`) → **retrain small rungs on `dogfood_v7`, then train `9B` and `27B`**.
    2. **Branch B — Efficiency/Speed Gain:** Hard floors pass, `heldout_bench_v2` sits in equivalence band `[-1.8 pp, +3.0 pp)` with `>= 30%` wall-clock/token reduction → **keep gate-passed `0.8B`/`2B`/`4B` checkpoints and fast-confirm `9B` and `27B` directly on `dogfood_v7`**.
    3. **Branch C — Regression:** Any hard floor fails or `heldout_bench_v2 < -1.8 pp` → **halt ladder and rebalance offending slice via the 6-stage failure funnel**.

## 5. Measured `v9.6` Outcomes Across All 5 Ladder Rungs (`Phases 567–569`)

- **Pilot & Routing (`Phase 567` → Branch B `CONFIRM_9B_27B_DIRECT`):** `0.8B` trained on `dogfood_v7` + `W-BFD` (`seq_len = 2048`) matched `dogfood_v6` on `166`-task `heldout_bench_v2` (`28/166` vs `29/166`, exact paired McNemar $p = 1.000$) while lifting `heldout_bench` (`43/52 = 82.7%` vs `42/52 = 80.8%`) and `vox_think` (`+6.3 pp`), cutting Metal peak memory by `26.0%` (`18,031 -> 13,341` MiB), and cutting wall-clock training time by **`56.5%` (`2.30x` faster)**. Per Branch B, `0.8B` promoted as `v4`, `2B` (`v3`) and `4B` (`v2`, `89/166 = 53.6%`) stayed untouched, and `9B` + `27B` confirmed directly on `dogfood_v7`.
- **Reasoning Depth Lesson (`dogfood_v7` `v1` → `v2`, `cf9d8df9a45c7470fb24dbd18c6027df`, `2,070` rows):** Terse 20–50 token 2-bullet math templates helped `0.8B` (`7.0% -> 16.4%` `math500_think`) but compressed `9B`'s multi-step self-verification (`50.8% -> 39.1%`, $p = 0.0041$). Replacing them with **18 exact-verified multi-step competition-math domains** + concrete per-statement Vox interpreter state tables (`dogfood_v7` `v2`, tagged `v2` on `vox-foundation/vox-mens-data-vox-lang`) and right-sized `rsLoRA` learning rates (`3.0e-5` on `9B`, `2.2e-5` on `27B`) produced clean gate passes across the entire ladder (`contracts/reports/mens-v96-ladder-summary.json`):

| Rung | Hub Revision | Corpus & Packing | Peak MiB | `heldout_bench` (`52`) | `heldout_bench_v2` (`166`) | `gsm8k_think` | `math500_think` | `vox_think` |
|---|---|---|---:|---:|---:|---:|---:|---:|
| **`0.8B`** | `v4` (`f00f2783`) | `dogfood_v7` (`W-BFD`, `2048`) | `13,341` | `43/52` (`82.7%`) | `28/166` (`16.9%`) | `35.9%` | `16.4%` | `21.9%` |
| **`2B`** | `v3` (`c7dec2e5`) | `dogfood_v6` (`1024`) | `22,537` | `39/52` (`75.0%`) | `40/166` (`24.1%`) | `53.9%` | `33.6%` | `40.6%` |
| **`4B`** | `v2` (`66073398`) | `dogfood_v6` (`1024`) | `42,708` | `42/52` (`80.8%`) | `89/166` (`53.6%`) | `81.2%` | `52.3%` | `67.2%` |
| **`9B`** | `v2` (`bbba2d39`) | `dogfood_v7` `v2` (`W-BFD`, `2048`) | `45,865` | `40/52` (`76.9%`) | `88/166` (`53.0%`, `+10.2 pp`) | `82.8%` ($p=0.42$) | `62.5%` (`+11.7 pp`) | `91.4%` (`+39.8 pp`) |
| **`27B`** | `v1` (`332d02fd`) | `dogfood_v7` `v2` (`W-BFD`, `1024`) | `28,492` (`-61.2%`) | `45/52` (`86.5%`) | **`136/166` (`81.9%`)** | `85.2%` ($p=0.69$) | `60.9%` ($p=0.70$) | **`99.2%` (`127/128`, $p=0.50$)** |
