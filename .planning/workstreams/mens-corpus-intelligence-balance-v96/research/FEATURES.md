# Feature Research: Corpus Composition, Curriculum Mix Ratios & Intelligence-vs-Efficiency Gating

**Domain:** Small-to-Medium Code & Hybrid-Reasoning SFT Corpus Design (`0.8B` → `27B` QLoRA Ladder) for a Low-Resource Compiler-Verified Language (`Vox`)
**Milestone:** `v9.6` (`mens-corpus-intelligence-balance-v96`)
**Target Artifact:** `dogfood_v7` (`2,200` target rows; hard gate band `2,000–2,400` rows)
**Researched:** 2026-11-26
**Confidence:** HIGH (grounded in direct audit of `dogfood_v6`, [mix.yaml](file:///Users/brbrainerd/dev/vox/mens/config/mix.yaml), [mix-vox-lang.yaml](file:///Users/brbrainerd/dev/vox/mens/config/mix-vox-lang.yaml), [domain-profiles.yaml](file:///Users/brbrainerd/dev/vox/mens/config/domain-profiles.yaml), [eval-gates-ladder.yaml](file:///Users/brbrainerd/dev/vox/mens/config/eval-gates-ladder.yaml), aggregate manifest distributions, and 2025–2026 SFT literature)

> **Benchmark Contamination Guard:** Held-out benchmark manifests ([heldout_bench/manifest.json](file:///Users/brbrainerd/dev/vox/mens/data/heldout_bench/manifest.json), [heldout_bench_v2/manifest.json](file:///Users/brbrainerd/dev/vox/mens/data/heldout_bench_v2/manifest.json), [heldout_bench_v2_canary/manifest.json](file:///Users/brbrainerd/dev/vox/mens/data/heldout_bench_v2_canary/manifest.json)) are referenced **strictly by aggregate category and construct counts**. Zero held-out task IDs, signatures, prompts, test harnesses, or reference answers appear in this document or in any training recommendation. All synthetic and harvested training rows MUST pass `eval-gate/leakage.rs` (`assert_no_text_leakage`) and [vox-source-pool.yaml](file:///Users/brbrainerd/dev/vox/mens/config/vox-source-pool.yaml) exclusion gates.

---

## 1. Empirical Diagnosis: Benchmark Demand vs. `dogfood_v6` Supply

### 1.1 Aggregate Held-Out Construct & Category Demand (Zero Prompt Leakage)

| Category / Construct Axis | `heldout_bench` v1 (`N=52`, compile + anti-stub) | `heldout_bench_v2` (`N=166`, strict execution) | `heldout_bench_v2_canary` (`N=64`, strict execution) | `2B` (`v6`) Measured Pass | Primary Construct & Capability Tested |
|---|---:|---:|---:|---:|---|
| `humaneval-vox` | 31 (`59.6%`) | 31 (`18.7%`) | 16 (`25.0%`) | `4/16` (`25.0%`) | Self-contained `fn`, helper `fn`, `Option`-safe indexing (`match xs[i]`), loops, numeric/string basics |
| `function` | 15 (`28.8%`) | 15 (`9.0%`) | 8 (`12.5%`) | `5/8` (`62.5%`) | Idiomatic `fn`, `list[T]`, `str` methods, float/int casts, accumulator loops |
| `algorithm` | 0 (`0.0%`) | 20 (`12.0%`) | 7 (`14.3%` -> `1/7`) | `1/7` (`14.3%`) | Dynamic programming, binary search, two-pointer, greedy, number theory, interval/subarray logic |
| `data_structures` | 0 (`0.0%`) | 20 (`12.0%`) | 7 (`14.3%` -> `1/7`) | `1/7` (`14.3%`) | Stack/queue simulation, associative lookup, monotonic structures, structural invariants over Vox `list`/ADTs |
| `matrix_grid` | 0 (`0.0%`) | 20 (`12.0%`) | 6 (`16.7%` -> `1/6`) | `1/6` (`16.7%`) | Nested `list[list[int]]` indexing, 2D traversal, boundary guards, grid transforms & DP |
| `string_parsing` | 0 (`0.0%`) | 20 (`12.0%`) | 6 (`0.0%` -> `0/6`) | **`0/6` (`0.0%`)** | Multi-state lexing, delimiters, escape handling, structural nesting, format validation & conversion |
| `adt_match` | 0 (`0.0%`) | 20 (`12.0%`) | 6 (`66.7%` -> `4/6`) | `4/6` (`66.7%`) | `type Name = \| Variant(...)` declarations + exhaustive `match` dispatch |
| `state_machine` | 0 (`0.0%`) | 10 (`6.0%`) | 4 (`0.0%` -> `0/4`) | **`0/4` (`0.0%`)** | Multi-state transition tables, event sequences, guard rules, stateful reducers & `state_machine` blocks |
| `endpoint_handler` (`query` / `mutation` / handler `fn`) | 0 (`0.0%`) | 10 (`6.0%`) | 4 (`n/r`) | — | Pure/stateful `query`, `mutation`, and policy/validation handler constructs |
| `action` (`@action` / `action`) | 2 (`3.8%`) | 0 (`0.0%`) | 0 (`0.0%`) | Regressed in v1 | First-class `action name(...) to T` server/UI action construct |
| `workflow` | 1 (`1.9%`) | 0 (`0.0%`) | 0 (`0.0%`) | Regressed in v1 | First-class `workflow name(...) to T` durable orchestration construct |
| `mutation` (standalone v1) | 1 (`1.9%`) | *(in `endpoint_handler`)* | *(in `endpoint_handler`)* | — | First-class `mutation name(...) to T` construct |
| `page` | 1 (`1.9%`) | 0 (`0.0%`) | 0 (`0.0%`) | At risk in v1 | First-class `page Name { ... }` declarative view surface |
| `test` | 1 (`1.9%`) | 0 (`0.0%`) | 0 (`0.0%`) | — | First-class `test name { assert(...) }` verification block |

### 1.2 Root-Cause Audit of `dogfood_v6` (`3,933` Rows) and Config Drift

Direct inspection of `target/dogfood_v6/train.jsonl` (`3,933` rows: `3,338` `code_only` [`84.9%`] + `595` `reasoning_trace` [`15.1%`]) against legacy `mens/data/train.jsonl` (`8,800+` rows) and the mix configs exposes **three structural defects** that explain every `v6` benchmark result:

1. **Massive Parameterized Template Cloning (`53.6%` of `dogfood_v6` is literal-substituted clones):**
   - `v94_synth_exec_verified` contributes **`2,109 / 3,933` rows (`53.6%`)**, where single problem skeletons are cloned **44× to 200×** with only constant/delimiter tweaks (e.g., `mod_mod_pipeline` × **200**, `str_fmt_ident_norm` × **55**, `str_kv_sum_key` × **55**, `str_delim_depth` × **44**, `ds_kv_map_exec` × **50**, `grid_grid_dp_path` × **50**, four `ep_*` stems × **50** each = **200**, `vm_trace_<k>_run` clones in `state_machine`).
   - Even `mit_teacher_rft_v94` (`98` rows) repeats `td_mod_batch_total` × **20** and `td_eval_plan_actions` × **17**.
   - **Why `2B` scored `0/4` on `state_machine` and `0/6` on `string_parsing` despite `220` and `218` nominal training rows:** QLoRA adapters (`r=16..32`) spent over half their gradient updates memorizing ~15 rigid parameterized AST templates instead of general FSM transition logic or general string lexing/parsing.
2. **Construct Starvation & Error-Repair Collapse (`heldout_bench` `80.8% -> 75.0%` regression):**
   - Comparing `dogfood_v6` against `mens/data/train.jsonl`:
     - `action`: **`0` rows** in `dogfood_v6` (`0.00%`) — yet `action` is `2/52` (`3.8%`) of `heldout_bench` v1.
     - `workflow`: **`2` rows** (`0.05%`, down from `21` in `train.jsonl`).
     - `page`: **`2` rows** (`0.05%`), `actor`: **`5` rows** (`0.13%`), `@mcp_tool` / `mcp_resource`: **`9` rows** (`0.23%`), `query`: **`12`**, `mutation`: **`12`**, `test`: **`17`**.
     - `error_correction` / repair traces: **`6` rows** (`+ 8` `vox_*_error_fix` = **`14` rows, `0.36%`**), down from **`308` `error_correction` + ~45 `*_error_fix` rows** in `train.jsonl`.
     - Direct `algorithm`: **`9` rows** (`0.23%`), while narrow clones `math_modular`, `list_window`, and `sorting_intervals` each occupied `220` rows (`660` rows total).
3. **Config Split-Brain (`mix.yaml` vs `mix-vox-lang.yaml` vs `dogfood_v6`):**
   - [mix.yaml](file:///Users/brbrainerd/dev/vox/mens/config/mix.yaml) includes `rust_source.jsonl` (`weight: 2.0`, `max_lines: 12000`) and `research-lane-sft.jsonl` (`max_lines: 500`) alongside `docs.jsonl` (`max_lines: 1500`).
   - [mix-vox-lang.yaml](file:///Users/brbrainerd/dev/vox/mens/config/mix-vox-lang.yaml) marks all code sources `optional: true` with no `max_lines` on `docs.jsonl`; [train_mixed_vox_lang.mix_report.json](file:///Users/brbrainerd/dev/vox/mens/data/train_mixed_vox_lang.mix_report.json) shows `6,969 / 7,089` emitted rows (`98.3%`) were documentation prose!
   - Meanwhile, `<think>` rows in `dogfood_v6` (`595` rows = `15.1%`) consist only of integer-output program traces (`vox_reasoning_literal_debug`: 238, `state_trace`: 163, `invariant_check`: 66) plus `128` `reasoning_replay` rows — **zero `<think> -> Vox code` synthesis traces** exist to transfer reasoning improvements (`vox_think` `27.3% -> 40.6%`) into `heldout_bench_v2` code generation.

---

## 2. 2025–2026 Literature Synthesis: Small-to-Medium Code & Hybrid-Reasoning SFT

| Finding / Paradigm | Primary Evidence (2025–2026) | Implication for MENS `0.8B–27B` Ladder (`dogfood_v7`) |
|---|---|---|
| **Less-Is-More (`1K–2.5K` High-Signal SFT) & Zero-Clone Diversity** | **LIMA**, **s1 (`s1K`, 1,000 rows; Muennighoff et al. 2025)**, **LIMO (`817` rows; Ye et al. 2025)**, and 2025 SLM QLoRA studies show `1,000–2,500` maximally diverse, non-redundant examples outperform `10K+` template-cloned datasets by preventing LoRA rank saturation and surface-token overfitting. | Collapse all parameterized `v94_synth_exec` and `mit_teacher_rft` clones to **`1` canonical problem per AST skeleton**. Target **`2,200` unique rows** (`2,000–2,400` band) rather than `3,933+` repetitive rows. |
| **Low-Resource Language Caveat on Sub-4B vs. 14B–32B** | `s1` and `LIMO` elicit *pre-existing* latent Python/math knowledge in `14B–32B` models. 2025–2026 low-resource DSL studies (e.g., Pharo/Smalltalk, niche functional DSLs) show base models have **zero pretraining prior** on novel grammar; sub-4B models (`0.8B`, `2B`, `4B`) cannot infer unseen syntax from reasoning traces alone. | Do not cut below `~2,000` rows: `dogfood_v7` needs **`~1,700` direct/repair Vox rows** so every Vox keyword (`fn ... to`, `type`, `match`, `Option` list indexing, `query`, `mutation`, `action`, `workflow`, `state_machine`, `actor`, `component`, `page`, `@mcp_tool`, `test`) appears across ≥30–180 distinct contexts. |
| **Qwen2.5-Coder Execution-Verified Mix & Back-Translation** | **Qwen2.5-Coder (Hui et al., arXiv:2409.12186)** pairs `~70%` diverse code generation/editing, `~15–20%` text-code/repair grounding, and `~10%` mathematical reasoning, using back-translation over human-written code + deterministic sandbox/unit-test verification to eliminate hallucinated APIs. | Prioritize (1) repo-mined idiomatic `.vox` (`vox-source-pool.yaml`) + back-translated prompts, (2) 100% compiler + `assert(...)` execution-verified problem-diverse codegen, and (3) strict cap (`<= 4%`) on prose docs Q&A. |
| **Qwen3 / Qwen3.5 Hybrid Thinking Fusion & Mode Separation** | **Qwen3 Technical Report (arXiv:2505.09388, Stage 3 Thinking Mode Fusion)** and 2025–2026 hybrid SFT analyses show two failure modes: (a) `<15%` `<think>` data degrades base RL reasoning (`math500_think`/`gsm8k_think`), while (b) `>35–40%` long-CoT causes *thinking leakage* into `code_only` mode and max-token truncation on `0.6B–4B` ("complexity cliff"). On-family teacher formatting avoids style-drift forgetting. | Set `<think>` share to **`22.7%` (`500 / 2,200` rows)**: `200` `<think> -> Vox code` traces + `130` Vox execution/invariant `<think>` traces + `170` general math/symbolic `<think>` replay rows. Enforce strict template separation (`response_mode: code_only` vs `reasoning_trace`) and cap `<think>` trace length at **≤384 tokens** for `seq_len: 1024` sub-4B safety. |
| **Compiler Error-Repair Traces in Low-Resource Code SFT** | 2025–2026 APR & *TraceCoder* studies demonstrate that general CoT does **not** automatically transfer to compiler error correction in low-resource languages; explicit `[Broken Code + Real Compiler Diagnostic] -> [Minimal Compiling Fix]` SFT (`8–12%` of mix) slashes syntax/typecheck failure rates on quantized SLMs. | Allocate **`200` rows (`9.1%`)** to **real `vox check` diagnostic repair pairs** (replacing legacy regex string-corruption like `"Invalid keyword 'fun'"`), targeting actual failure-funnel bottlenecks (`Option[T]` indexing, `to` return types, ADT `match` exhaustiveness, `let mut`, construct block syntax). |
| **Replay Anchor Against Catastrophic Forgetting** | Continual LoRA/QLoRA SFT studies (2025) find `7–10%` general math/logic replay interleaved uniformly across epochs prevents catastrophic forgetting on `0.5B–4B` adapters while preserving plastic capacity for target syntax. | Dedicate **`170` rows (`7.7%`)** to general math/symbolic `<think>` replay (strictly hash-disjoint from `gsm8k_think` and `math500_think` eval slices), interleaved across all curriculum epochs. |

---

## 3. Feature Landscape for `dogfood_v7`

Legend: **TS** = Table Stakes (must ship in `v9.6`), **DIFF** = Differentiator (high-leverage intelligence gain), **ANTI** = Anti-Feature (explicitly banned).

| ID | Feature | Class | Why It Matters | Complexity | Builds On / Notes |
|---|---|---|---|---|---|
| **F-1** | **AST-Skeleton & Stem Deduplication (`1` problem per row)** | **TS** | Eliminates the `2,109` template-cloned rows (`44–200×` repeats) that caused QLoRA rank memorization and `0%` generalization on unseen `state_machine` / `string_parsing` tasks | LOW-MED | Normalize identifiers + strip literal constants -> AST structural hash + source-stem cap (`max 1` per synthetic template; `max 3` distinct slices per large real `.vox` app file) |
| **F-2** | **First-Class Vox Construct Floor Gate (`13` constructs)** | **TS** | Directly fixes `heldout_bench` `80.8% -> 75.0%` regression caused by `0` `action`, `2` `workflow`, `2` `page` rows in `dogfood_v6` | LOW | Hard pre-train CI gate verifying minimum row counts per construct (`action >= 45`, `workflow >= 45`, `page >= 35`, `state_machine >= 180`, etc.) |
| **F-3** | **Real Compiler-Diagnostic Repair Corpus (`200` rows, `9.1%`)** | **TS** | Attacks `parse_fail` and `typecheck_fail` directly using real `vox check` compiler diagnostics instead of synthetic regex typos; restores dropped `error_correction` capability | MED | Mutate valid ASTs (missing `match` on `list[i]`, `->` vs `to`, missing `mut`, non-exhaustive ADT `match`, malformed `action`/`workflow`/`page`), capture real `vox check` stderr, verify fixed target compiles & passes assertions |
| **F-4** | **Hybrid `<think>` Budget (`22.7%`: `15.0%` Vox `<think>` + `7.7%` Math Replay)** | **TS** | Preserves `gsm8k_think`, `math500_think`, and `vox_think` McNemar collateral gates while preventing verbose `<think>` leakage into greedy `code_only` inference | MED | `500 / 2,200` rows (`200` `<think> -> Vox code` + `130` Vox state/invariant `<think>` + `170` math `<think>` replay); `code_only` (`1,700` rows) uses direct non-thinking template |
| **F-5** | **Bridge `<think> -> Executable Vox Code` Traces (`200` rows)** | **DIFF** | `dogfood_v6` only trained `<think>` to emit integer trace answers (`vox_reasoning_*`), never executable `.vox` code. Bridging `<think>` planning into verified Vox code unlocks test-time reasoning for hard `algorithm`, `state_machine`, and `string_parsing` problems | MED | Concise `120–384` token `<think>` invariant/edge-case plan followed by compile+assertion-verified `.vox` completion |
| **F-6** | **Orthogonal Structural Diversity in Zero-Cell Categories (`state_machine`, `string_parsing`, `algorithm`, `data_structures`, `matrix_grid`)** | **DIFF** | Directly targets `2B` canary bottlenecks (`0/4` `state_machine`, `0/6` `string_parsing`, `1/7` `algorithm`, `1/7` `data_structures`, `1/6` `matrix_grid`) via genuine algorithmic breadth (`150–190` distinct problems per family) | HIGH | Zero overlap with held-out manifests; enforced by `assert_no_text_leakage` n-gram & AST-shape checks + 100% `__vox_eval` assertion execution |
| **F-7** | **Cohesive Multi-Construct `.vox` Modules (`100` rows, `4.5%`)** | **DIFF** | Real Vox development writes multi-declaration files (`type` + helper `fn` + `query`/`mutation`/`action`/`workflow` + `component`/`page` + `test`), not isolated 10-line functions | MED | Harvested from `apps/`, `examples/golden/`, `scripts/` + back-translated cohesive specs (`40–140` LoC, `<= 1,400` tokens) |
| **F-8** | **Sub-4B vs. `9B–27B` Token-Budget & Curriculum Adaptation** | **DIFF** | Protects `0.8B`/`2B`/`4B` (`seq_len: 1024`) from `<think>` truncation cliffs while letting `9B`/`27B` (`seq_len: 2048`, `r64` rsLoRA) exploit full multi-construct and deeper reasoning context | LOW | Shared `dogfood_v7` SSOT (`2,200` rows) with `<think> <= 384` tokens on `1024`-ctx rungs and interleaved 3-epoch difficulty curriculum |
| **F-9** | **Parameterized Constant/Identifier Cloning (`vm_trace_0..219`)** | **ANTI** | Inflates dataset size (`+1.8×` GPU time) while collapsing adapter rank onto trivial surface variations | n/a | Hard-block in corpus validator: reject any stem/AST-skeleton cluster `> 1` synthetic row |
| **F-10** | **Uncapped Documentation Prose in `vox-lang` SFT (`6,969` rows in `mix-vox-lang.yaml`)** | **ANTI** | Dilutes code token loss weight to `<5%`, teaching markdown prose instead of compiling `.vox` syntax | n/a | Cap `vox_docs_idiom_qa` at **`80` rows (`3.6%`)** and require every kept Q&A row to contain a compiling `.vox` block |
| **F-11** | **Cross-Domain Rust / Speech / Agent-JSON Leakage in `vox-lang` Adapter** | **ANTI** | Causes sub-4B models to emit Rust `fn foo() -> i32`, `Vec<T>`, `.iter()` instead of Vox `fn foo() to int`, `list[T]` | n/a | Keep `rust_source.jsonl` (`mix-rust.yaml`) and `tool_traces` (`mix-harness.yaml`) strictly out of `dogfood_v7` |
| **F-12** | **Benchmark-Targeted Prompt Paraphrasing ("Teaching to the Test")** | **ANTI** | Invalidates `heldout_bench_v2` as an honest capability estimator | n/a | Author/distill from general CS & Vox construct taxonomies only; gate every row through `eval-gate/leakage.rs` against both `heldout_bench` and `heldout_bench_v2` |

---

## 4. Exact `dogfood_v7` Corpus Specification (`2,200` Target Rows)

### 4.1 Response-Mode Macro Balance

| Response Mode | Target Rows | Share of `2,200` | Acceptable Band (`2,000–2,400` total) | Formatting & Loss Rule |
|---|---:|---:|---:|---|
| **Direct Code & Repair (`code_only`)** | **1,700** | **77.3%** | `1,540–1,860` (`75.0%–79.0%`) | Direct ChatML assistant output (valid `.vox` code, or concise 1-sentence idiom note + `.vox` block in `vox_docs_idiom_qa`); zero `<think>` tags |
| **Vox `<think>` Codegen (`reasoning_trace` -> `.vox`)** | **200** | **9.1%** | `180–230` (`8.5%–10.0%`) | `<think>\n[120–384 tok invariant/state/edge-case plan]\n</think>\n` + compile & assertion-verified `.vox` code |
| **Vox `<think>` Execution / Invariant / Debug (`reasoning_trace`)** | **130** | **5.9%** | `110–150` (`5.0%–6.5%`) | `<think>\n[step-by-step state/type trace]\n</think>\n` + exact final value / invariant verdict (`1` unique program per row) |
| **General Math & Symbolic `<think>` Replay (`reasoning_trace`)** | **170** | **7.7%** | `150–200` (`7.0%–8.5%`) | `<think>\n[multi-step math derivation]\n</think>\n` + final answer; zero hash/n-gram overlap with `gsm8k_think` & `math500_think` |
| **Subtotal `<think>` (`reasoning_trace`)** | **500** | **22.7%** | **`440–580` (`20.0%–25.0%`)** | Matches the `20–25%` hybrid `<think>` target; interleaved uniformly across epochs |
| **TOTAL `dogfood_v7`** | **2,200** | **100.0%** | **`2,000–2,400` (`100.0%`)** | **100% deduplicated (`1` problem per synthetic AST skeleton); `~44%` smaller than `dogfood_v6` (`3,933`)** |

### 4.2 Exact 15-Category Quota Table

| # | Bucket | Category ID | `code_only` Rows | `<think>` Rows | Total Rows | `%` of `2,200` | Band (`min–max`) | Verification & Diversity Contract (`1` Problem / Row) |
|---:|---|---|---:|---:|---:|---:|---:|---|
| 1 | **A. Algorithmic & Core `fn`** | `function_idioms` (incl. `humaneval_verified` eligible) | 190 | 20 | **210** | `9.5%` | `190–230` | `133` training-eligible `humaneval-vox` + `77` repo/curated `fn` tasks; covers `Option` indexing, tuples, casts, stdlib `list`/`str` |
| 2 | **A. Algorithmic & Core `fn`** | `algorithm` | 150 | 40 | **190** | `8.6%` | `170–210` | `190` **distinct** algorithms across 8 subfamilies (~24 each): 1D/2D DP, binary search on answer/index, two-pointer/sliding window, greedy/intervals, recursion/backtracking, prefix/difference arrays, number theory/modular math, sorting/order statistics |
| 3 | **A. Algorithmic & Core `fn`** | `data_structures` | 120 | 30 | **150** | `6.8%` | `135–165` | `150` **distinct** DS problems: explicit stacks, monotonic stacks/queues, ring buffers, associative bucket maps/sets in pure Vox, adjacency-list BFS/DFS/toposort, union-find, interval/segment lists |
| 4 | **A. Algorithmic & Core `fn`** | `string_parsing` | 120 | 30 | **150** | `6.8%` | `135–165` | `150` **distinct** lexers/parsers (fixes `0/6` canary): multi-delimiter tokenizers, quote/escape scanners, recursive/stack bracket & tag validators, structured line/record formats, identifier/case normalizers, radix/numeral codecs |
| 5 | **A. Algorithmic & Core `fn`** | `matrix_grid` | 100 | 20 | **120** | `5.5%` | `105–135` | `120` **distinct** 2D grid problems (fixes `1/6` canary): row/col/diagonal reductions, transpose/rotate/spiral, 4/8-neighbor stencil & perimeter scans, connected components, grid path/DP |
| 6 | **B. ADTs & Stateful Modeling** | `adt_match` | 145 | 25 | **170** | `7.7%` | `155–185` | `170` **distinct** algebraic data types (`type T = \| ...`): multi-variant payloads, nested `match`, `Option`/`Result` pipelines, expression AST evaluators, domain rule engines |
| 7 | **B. ADTs & Stateful Modeling** | `state_machine` | 145 | 35 | **180** | `8.2%` | `165–195` | `180` **distinct** FSMs (fixes `0/4` canary): `110` ADT+`match` deterministic state-transition reducers (protocols, lifecycle guards, undo/redo, rate/quota/breaker machines) + `70` first-class Vox `state_machine` keyword blocks |
| 8 | **C. Vox Surface Constructs** | `endpoint_handler` (`query` / `mutation` / `action` / `routes`) | 140 | 0 | **140** | `6.4%` | `125–155` | Restores v1 web/API constructs: `>= 45` `action`/`@action`, `>= 40` `query`, `>= 40` `mutation`, `>= 15` `routes`/`@server` handlers; compile + harness verified |
| 9 | **C. Vox Surface Constructs** | `workflow_actor_mcp` (`workflow` / `actor` / `@mcp_tool`) | 110 | 0 | **110** | `5.0%` | `95–125` | Restores orchestration/agentic constructs: `>= 45` `workflow` (+ `activity`), `>= 30` `actor` (+ `scheduled`), `>= 35` `@mcp_tool` / `@mcp_resource` |
| 10 | **C. Vox Surface Constructs** | `ui_fullstack` (`component` / `page` / `table`) | 100 | 0 | **100** | `4.5%` | `90–115` | Restores declarative UI/schema constructs: `>= 35` `page`, `>= 45` `component` (reactive state/props), `>= 20` `table` / `loading` / form blocks |
| 11 | **C. Vox Surface Constructs** | `multi_construct_file` (`vox_module_cohesive` + `test`) | 100 | 0 | **100** | `4.5%` | `90–115` | Full `40–140` LoC cohesive `.vox` modules combining `type` + `fn` + (`action`/`query`/`mutation`/`workflow`/`state_machine`/`component`/`page`) + `>= 50` explicit `test name { assert(...) }` blocks |
| 12 | **D. Repair & Grounded Q&A** | `error_correction` (compiler diagnostic -> fix) | 200 | 0 | **200** | `9.1%` | `180–220` | `[Broken .vox + Real vox check diagnostic] -> [Minimal Compiling & Passing .vox]`: `50` parser/keyword (`to`, braces, blocks), `70` `Option`/list-index & type mismatch, `40` ADT `match` exhaustiveness/mutability, `40` `action`/`workflow`/`state_machine`/`page` errors |
| 13 | **D. Repair & Grounded Q&A** | `vox_docs_idiom_qa` | 80 | 0 | **80** | `3.6%` | `60–95` | High-signal Vox syntax/idiom Q&A containing verified compiling `.vox` blocks (hard ceiling `<= 4.0%` of corpus) |
| 14 | **E. Dedicated `<think>`** | `vox_reasoning_trace` | 0 | 130 | **130** | `5.9%` | `115–145` | `1` unique `.vox` program per row: `50` literal execution traces, `45` loop/FSM state traces, `35` invariant/bug-localization diagnoses |
| 15 | **E. Dedicated `<think>`** | `math_symbolic_replay` | 0 | 170 | **170** | `7.7%` | `155–190` | Multi-step arithmetic, combinatorics, modular algebra & logic `<think>` chains; `blake3`/n-gram verified disjoint from `gsm8k_think` & `math500_think` |
| — | **TOTAL** | **All 15 Categories** | **1,700** | **500** | **2,200** | **100.0%** | **`2,000–2,400`** | **Zero template clones; 100% `.vox` outputs pass `vox check`; algorithmic/FSM/handler rows pass `assert(...)` harnesses** |

### 4.3 Mandatory Construct Floor Matrix (Pre-Train CI Gate)

Every `dogfood_v7` build MUST fail closed before GPU launch if any Vox construct falls below its floor across the `2,200` rows (a single multi-construct file may satisfy up to 3 construct counters):

| Vox Construct | `dogfood_v6` Actual | `dogfood_v7` Hard Floor | Primary Feeding Categories |
|---|---:|---:|---|
| `fn ... to ...` | ~3,200 (cloned) | `>= 1,200` unique | Categories 1–7, 11, 12 |
| `type ... = \| ...` + `match` | ~262 (cloned) | `>= 320` unique | `adt_match` (170), `state_machine` (110+), `multi_construct_file`, `error_correction` |
| `state_machine` (explicit keyword + FSM reducers) | 220 (`1` stem cloned) | `>= 180` unique (`>= 60` keyword + `>= 110` FSM `fn`/ADT) | `state_machine`, `multi_construct_file`, `error_correction` |
| `action` / `@action` | **0** | **`>= 50` unique** | `endpoint_handler`, `multi_construct_file`, `error_correction` |
| `query` | 12 | **`>= 50` unique** | `endpoint_handler`, `multi_construct_file` |
| `mutation` | 12 | **`>= 50` unique** | `endpoint_handler`, `multi_construct_file` |
| `workflow` (+ `activity`) | 2 | **`>= 50` unique** | `workflow_actor_mcp`, `multi_construct_file`, `error_correction` |
| `actor` (+ `scheduled`) | 5 | **`>= 30` unique** | `workflow_actor_mcp`, `multi_construct_file` |
| `@mcp_tool` / `@mcp_resource` | 9 | **`>= 35` unique** | `workflow_actor_mcp`, `multi_construct_file` |
| `component` | 40 | **`>= 55` unique** | `ui_fullstack`, `multi_construct_file`, `error_correction` |
| `page` | 2 | **`>= 40` unique** | `ui_fullstack`, `multi_construct_file`, `error_correction` |
| `table` | 43 | **`>= 25` unique** | `ui_fullstack`, `multi_construct_file` |
| `test ... { assert(...) }` | 17 | **`>= 65` unique** | `multi_construct_file`, `function_idioms`, `error_correction` |
| Compiler `error_correction` | 14 | **`>= 180` unique** | `error_correction` (Category 12) |

### 4.4 Scale-Aware Curriculum Delivery (`0.8B / 2B / 4B` vs. `9B / 27B`)

Keep **one canonical `dogfood_v7/train.jsonl` (`2,200` rows)** across all 5 rungs so paired cross-rung discrimination remains apples-to-apples, while adapting two scale-sensitive knobs:

| Parameter / Policy | Sub-4B Tier (`0.8B`, `2B`, `4B`) | Mid/High-Capacity Tier (`9B`, `27B`) | Rationale |
|---|---|---|---|
| `seq_len` | `1024` (or `1536` if Metal budget permits on `2B`/`4B`) | `2048` | Matches [domain-profiles.yaml](file:///Users/brbrainerd/dev/vox/mens/config/domain-profiles.yaml) & `CAP-27B` verified chunked-`lm_head` recipe |
| `<think>` Token Ceiling | **Hard cap `<= 384` tokens** (`median ~200` tok) so `<think> + </think> + .vox` always fits `< 960` tokens | Up to `640` tokens allowed if teacher-generated, though `<= 384` concise CoT remains preferred | Prevents truncated `</think>` on `1024`-ctx models (which causes `0%` `no_code` failures at eval time) |
| LoRA Capacity | `r=16..32`, `alpha=32` | `r=64` rsLoRA (`alpha=8 --use-rslora`), chunked `lm_head` | Sub-4B overfits at high rank on `2.2K` rows; `9B`/`27B` leverage `r64` rsLoRA to absorb both rare Vox syntax and multi-step DP/FSM logic |
| Epoch Curriculum Ordering | **3 epochs**, difficulty-gated (`epoch 1: diff <= 4`, `epoch 2: diff <= 7`, `epoch 3: diff <= 10`), **with `math_symbolic_replay` (`170` rows) + `error_correction` (`200` rows) stratified evenly across all 3 epochs** | **2–3 epochs** (`2` epochs on `27B` per `CAP-27B` recipe), full-shuffle with sequence packing + token-normalized grad-accum | Uniform replay interleaving prevents late-epoch catastrophic forgetting of `math500_think` / `gsm8k_think` |
| Loss Weighting (`mix.yaml` / `mix-vox-lang.yaml` unification) | Unify `mix-vox-lang.yaml` to point at verified `dogfood_v7` lanes (`weight: 1.0` uniform on deduplicated `2,200` rows; `optional: false` fail-closed; `docs` capped in-corpus at `80` rows) | Identical | Eliminates `6×` vs `1×` effective-epoch distortion and fixes the `98.3%` docs fallback bug in [mix-vox-lang.yaml](file:///Users/brbrainerd/dev/vox/mens/config/mix-vox-lang.yaml) |

---

## 5. Empirical Decision Criterion: "Intelligence Gain" vs. "Efficiency / Speed Gain"

### 5.1 Statistical Resolution of the Evaluation Suite

All comparisons between `dogfood_v7` and `dogfood_v6` MUST be **paired item-by-item** under identical greedy decode settings and system prompt hashes:

- **`heldout_bench_v2` (`N = 166` execution-verified tasks — Primary Intelligence Oracle):**
  - `1` task = `0.602 pp`.
  - Under paired exact one-sided McNemar test ($H_1: p_{v7} > p_{v6}$ at $\alpha = 0.05$), let $b$ = tasks solved by `v7` only and $c$ = tasks solved by `v6` only:
    - At low discordance ($b + c = 10$): requires $b \ge 8, c \le 2$ ($\Delta = +3.6\text{ pp}$, exact $p = 0.055$) or $b \ge 6, c = 0$ ($\Delta = +3.6\text{ pp}$, exact $p = 0.016$).
    - At typical small-model discordance ($b + c = 22$, `~13%` item turnover): requires **$b \ge 16, c \le 6$ (`+10` net tasks = `+6.0 pp`, exact $p = 0.026$)** or **$b \ge 15, c \le 6$ (`+9` net tasks = `+5.4 pp`, exact $p = 0.039$)**.
    - Pooled across two pilot rungs `{0.8B, 2B}` ($N_{\text{paired}} = 332$ item-rung pairs at $b + c \approx 40$): exact McNemar detects **`+3.9 pp` (`+13` net tasks across both rungs, e.g., `b=26, c=13`, exact $p = 0.027$)**.
- **`heldout_bench_v2_canary` (`N = 64` — Fast Screening Gate Only):**
  - `1` task = `1.56 pp`; standalone exact McNemar needs `+6` to `+7` net tasks (`+9.4 to +10.9 pp`). Use `N=64` canary **only** for fast smoke/abort screening; always run full `N=166` `heldout_bench_v2` on the `2B-v7` (and `0.8B-v7`) pilot before making the `4B` retrain decision.
- **`heldout_bench` v1 (`N = 52` — Construct Syntax & Anti-Regression Gate):**
  - `1` task = `1.92 pp`. Recovering `2B` from `75.0% (39/52)` back to `>= 80.8% (42/52)` requires **`>= +3` net tasks** (specifically recovering `action` + `workflow`).
- **Collateral Reasoning Gates (`gsm8k_think`, `math500_think`, `vox_think`, `3 × 128` items):**
  - Governed by [eval-gates-ladder.yaml](file:///Users/brbrainerd/dev/vox/mens/config/eval-gates-ladder.yaml) (`collateral_damage.alpha: 0.05`, `block: true`).

### 5.2 Staged Pilot Protocol (Respecting Live `4B-v6` GPU Run)

1. **Wait for `4B-v6` (`task-27614`) to complete naturally** on Metal and record its baseline metrics (`heldout_bench_v2`, `heldout_bench` v1, `3 × 128` collateral slices, `train_wall_secs`).
2. **Build & lint `dogfood_v7` (`2,200` rows)** CPU-side (dedup hash check, 14-construct floor check, `assert_no_text_leakage`, `vox check` + harness verification).
3. **Run Fast Sub-4B Pilot (`0.8B-v7` + `2B-v7`)** on `dogfood_v7` (`~44%` fewer rows than `v6`), recording wall-clock speedup and full paired evaluations (`N=166` `heldout_bench_v2`, `N=52` `heldout_bench`, `3 × 128` `<think>` slices, and 6-stage failure funnel).
4. **Apply the Three-Way Decision Gate below** to decide whether to retrain `4B` (and promote `0.8B-v7`/`2B-v7`) vs. keep sub-4B `v6` checkpoints and proceed directly to `9B-v7` and `27B-v7`.

### 5.3 Formal Decision Matrix: Intelligence Gain vs. Efficiency/Speed Gain

#### Prerequisite Hard Floors (Required for Both Branch A and Branch B)
- **HF-1 (Zero Collateral Forgetting):** `gsm8k_think`, `math500_think`, and `vox_think` pass paired McNemar non-regression (`p_regress >= 0.05`) vs. base and vs. `v6`.
- **HF-2 (v1 Construct Floor & Anti-Stub):** `heldout_bench` v1 achieves **`>= 80.8%` (`>= 42/52`)** on `2B-v7` (eliminating the `75.0%` `v6` dip, with `action` and `workflow` compiling & passing anti-stub `>= 0.92`).
- **HF-3 (Mode Purity):** `<think>` tag leakage rate in `code_only` evaluations is **`<= 1.0%`** (`<= 1 / 166` items), and max-token `truncation_rate` does not increase by `> 2.0 pp` vs. `v6`.

| Verdict Branch | Quantitative Trigger Criteria (Measured on `0.8B-v7` & `2B-v7` vs. `v6` Paired on `N=166` `heldout_bench_v2`) | Mechanistic Diagnosis | Operational Action on the 5-Rung Ladder |
|---|---|---|---|
| **BRANCH A: Intelligence Gain** *(Retrain Sub-4B Ladder)* | Hard Floors `HF-1..3` pass **AND ANY ONE** of:<br>1. **Paired Significance (`I-1`):** One-sided exact McNemar `v7 > v6` on `2B` `heldout_bench_v2` (`N=166`) reaches **$p \le 0.05$** (e.g., $\Delta \text{Pass@1} \ge +5.4\text{ pp}$ / `+9` net tasks at typical discordance, or `b >= 6, c = 0`), **OR** pooled paired McNemar across `{0.8B, 2B}` (`N=332`) reaches **$p \le 0.025$** with $\Delta_{0.8\text{B}} \ge 0$ and $\Delta_{2\text{B}} \ge +3.6\text{ pp}$ (`+6` net tasks).<br>2. **Zero-Cell Unblocking + Net Lift (`I-2`):** `2B` `heldout_bench_v2` improves by **$\Delta \text{Pass@1} \ge +3.0\text{ pp}$ (`>= +5` net tasks on `N=166`)** with regressions $c \le 3$, **AND** unblocks **both** `2B` zero-cell categories (`state_machine >= 2/10 [20%]` and `string_parsing >= 4/20 [20%]` on full v2).<br>3. **Syntax/Type Funnel Breakthrough (`I-3`):** `2B` `Pass@1` improves by `>= +2.4 pp` (`>= +4` tasks) **AND** `(parse_fail + typecheck_fail)` drops by **`>= 25%` relative** while `vox_think` improves or holds (`>= 40.6%`), yielding **`>= +8.0 pp`** gain on `repair@2` (1 compiler-diagnostic retry). | `dogfood_v6` was bottlenecked by template-clone rank saturation and missing construct/repair coverage; `dogfood_v7` genuinely expands sub-4B functional intelligence. | 1. Promote `0.8B-v7` and `2B-v7`.<br>2. **Retrain `4B` on `dogfood_v7`** (comparing `4B-v7` paired against `4B-v6` on `N=166`).<br>3. Train `9B-v7` and `27B-v7` on `dogfood_v7`. |
| **BRANCH B: Efficiency / Speed Gain** *(Keep `0.8B/2B/4B` `v6`, Fast-Confirm `9B/27B` on `v7`)* | Hard Floor `HF-1` & `HF-3` pass, **AND ALL** of:<br>1. **Statistical Equivalence on v2:** `2B` `heldout_bench_v2` (`N=166`) delta `v7 - v6` lies in **`[-1.8 pp, +3.0 pp)`** (`-3` to `+4` net tasks; two-sided exact McNemar $p > 0.20$) without meeting `I-1..3`.<br>2. **Capacity-Bound Residual Funnel:** Remaining `2B` failures in `state_machine`, `string_parsing`, and `algorithm` are dominated by **`assertion_fail` (`>= 65%` of fails)** rather than `parse_fail` / `typecheck_fail` — proving `0.8B–4B` are parameter-capacity limited on multi-step logic rather than syntax-starved.<br>3. **Measured Throughput Win:** `dogfood_v7` reduces training wall-clock time (`train_wall_secs`) and supervised tokens by **`>= 30%`** (expected `~40–45%` from `3,933 -> 2,200` rows) at non-inferior `Pass@1` and `collateral_damage` scores. | Deduplicating `3,933 -> 2,200` rows removed redundant gradient steps without losing signal, while hard algorithmic/FSM ceilings require `9B`/`27B` model capacity. | 1. **Do NOT retrain `4B`** (saves a multi-hour Metal QLoRA cycle); retain `4B-v6` (and keep `0.8B-v6`/`2B-v6` unless `v7` is non-negative on v2 *and* fixes v1 `75.0% -> >= 80.8%`, in which case swap the already-trained `0.8B-v7`/`2B-v7` for free).<br>2. **Deploy `dogfood_v7` directly to `9B` and `27B`**, harvesting the **`~40–45%` wall-clock savings** where Metal GPU hours are most expensive (`CAP-27B` `r64` rsLoRA) while giving `9B`/`27B` clean construct + `<think>` coverage. |
| **BRANCH C: Regression / Mix Defect** *(Halt & Rebalance)* | **ANY** of:<br>1. `2B` `heldout_bench_v2` drops **`< -1.8 pp`** (`<= -4` net tasks on `N=166`) or one-sided regression McNemar $p < 0.10$.<br>2. Any collateral slice (`gsm8k_think`, `math500_think`, `vox_think`) fails `eval-gates-ladder.yaml` ($\alpha = 0.05$).<br>3. `heldout_bench` v1 remains `< 80.8%` (`< 42/52`) or `<think>` mode leakage exceeds `1.0%`. | Quota imbalance, synthetic prompt mismatch, or `<think>` mode contamination introduced a regression. | **STOP ladder.** Inspect per-category discordant losses ($c$) and 6-stage funnel shift (`no_code / parse / typecheck / anti_stub / limit / assertion`), patch the specific `dogfood_v7` category quota, and re-run `2B` before touching `4B`/`9B`/`27B`. |

---

## 6. Concrete Recommendations for Roadmap Phases (`v9.6`)

1. **Corpus Deduplication & Construct-Floor Validator (CPU-Only Phase while `4B-v6` Finishes):**
   - Build a deterministic `.vox` / Rust corpus validator over `target/dogfood_v7/train.jsonl` enforcing: (a) total rows in `[2,000, 2,400]` (target `2,200`), (b) `max 1` row per synthetic stem / normalized AST skeleton, (c) all 14 construct floors in Section 4.3, (d) `<think>` share in `[20.0%, 25.0%]` (`target 22.7%`) with `<think> <= 384` tokens, and (e) `assert_no_text_leakage` clean against both [heldout_bench/manifest.json](file:///Users/brbrainerd/dev/vox/mens/data/heldout_bench/manifest.json) and [heldout_bench_v2/manifest.json](file:///Users/brbrainerd/dev/vox/mens/data/heldout_bench_v2/manifest.json).
2. **Gap-Fill Synthesis Focused on the 4 Starved Axes:**
   - Replace the `2,109` cloned `v94_synth_exec` rows with `1`-per-problem execution-verified tasks across `algorithm` (`190`), `state_machine` (`180`, split `110` ADT-FSM + `70` `state_machine` blocks), `adt_match` (`170`), `data_structures` (`150`), `string_parsing` (`150`), and `matrix_grid` (`120`).
   - Harvest + back-translate first-class Vox constructs (`action`, `workflow`, `page`, `query`, `mutation`, `actor`, `@mcp_tool`, `component`, `table`, `test`) to `450` rows and generate `200` real `vox check` diagnostic `error_correction` pairs + `200` `<think> -> Vox code` bridge rows.
3. **Unify [mix.yaml](file:///Users/brbrainerd/dev/vox/mens/config/mix.yaml) and [mix-vox-lang.yaml](file:///Users/brbrainerd/dev/vox/mens/config/mix-vox-lang.yaml):**
   - Make missing primary code sources fail closed (`optional: false`) and enforce `max_lines: 80` on documentation Q&A so `mix-vox-lang.yaml` can never silently emit `98.3%` docs prose again.
4. **Execute `0.8B-v7` + `2B-v7` Pilot After `4B-v6` Exits, Then Gate `4B` vs. `9B/27B` via Section 5.3:**
   - Pre-register the Section 5.3 thresholds (`Branch A` vs. `Branch B` vs. `Branch C`) before running `2B-v7` eval so the `4B` retrain vs. `9B/27B` fast-confirm decision is automatic, objective, and auditable.
