# Pitfalls, Contamination & Statistical Gates Research (`v9.6`)

**Workstream:** `mens-corpus-intelligence-balance-v96`
**Milestone:** `v9.6` — High-Signal Deduplicated Corpus (`dogfood_v7`), Gap-Filled Intelligence & Adaptive Ladder Routing
**Researched:** 2026-11-26
**Confidence:** HIGH on repository mechanics, artifact measurements, and statistical math (verified directly from `crates/vox-ml-cli/src/commands/mens/eval_gate/`, `crates/vox-eval/src/`, `mens/config/eval-gates-ladder.yaml`, `mens/runs/*`, and `contracts/reports/mens-*.json`); MEDIUM-HIGH on SFT curriculum scaling dynamics across `0.8B`–`27B`.

---

## Phase Map & Enforcement Matrix (`Phases 565–569`)

All guards below map to the five phases of Milestone `v9.6`:

| Phase | Scope | Core Responsibility |
|---|---|---|
| **565** | Live `4B` (`v6`) Guard, Baseline Audit & Firewall Hardening | Wait cleanly for active Metal `4B` (`task-27614`), snapshot `v6` baselines (`0.8B`/`2B`/`4B`), and close leakage/containment blind spots before `dogfood_v7` is built. |
| **566** | Construct-Stratified Deduplication (`dogfood_v7`) & `v4`/`v5` Restoration | Compress `dogfood_v6` (`3,933` → `~2,100–2,400` rows) by collapsing parametric clones while restoring `v4` constructs (`action`/`workflow`/`error_correction`) and preserving `v5` `<think>` + `reasoning_replay` invariants. |
| **567** | Execution-Verified Gap-Fill & Richness Floor Verification | Add compiler- and harness-verified gap-fill rows for tail constructs and `heldout_bench_v2` failure modes behind a strict benchmark-blind contamination firewall. |
| **568** | Fast `0.8B` Full-`166` Intelligence-vs-Speed Gate & Adaptive Routing | Train `0.8B` on `dogfood_v7`, score the **full `166`-item `heldout_bench_v2`** (~4–6 min) + `384`-item collateral suite, and execute the pre-registered adaptive routing rule. |
| **569** | Conditional Ladder Execution (`2B`/`4B` Retrain vs `9B`/`27B` Confirmation) & Hub Gate | Execute routed rungs under ceiling-aware collateral checks (including verbose `<think>` length gates for `9B`/`27B`) and promote only paired non-regressed / improved adapters. |

### Master Pitfall Ledger

| ID | Failure Mode | Early Warning Sign | Deterministic Automated Guard | Phase |
|---|---|---|---|---|
| **P1** | Rebuilding `vox-ml-cli` or Metal plugin dylib during live GPU run | Active `vox-ml-cli` crashes with `SIGBUS` / `Code Signature Invalid` or Metal OOM | Process-table lock check (`pgrep -f vox-ml-cli`) + isolated `--target-dir` for CPU checks; zero `cargo build --release` while `task-27614` runs | **565–569** |
| **P2** | `--force-restart` / `--output-dir` reuse overwriting `v6` baselines | `mens/runs/qwen3.5-*` loses `v6` adapter weights & telemetry before paired diff | Versioned run dirs (`mens/runs/qwen3.5-<size>-v7`) + non-empty `candle_qlora_adapter.safetensors` refusal guard | **565, 568, 569** |
| **P3** | Exact-whitespace dedup missing parametric clones vs fuzzy dedup erasing rare syntax | `v94_synth_exec` still >50% of corpus OR rare categories (`workflow`, `page`, `test`) drop below floor | AST-skeleton / template-ID cap (`<= 25–35` per synthetic generator) + category-stratified minimum quotas | **566** |
| **P4** | Standalone compiler check stripping `action`/`workflow`/`error_correction` rows | `2B` dips `42/52 -> 39/52` (< `0.8B`); `0.8B` `construct_richness_mean` hits `0.125` cliff (`0.000` margin) | Context-wrapped module Harness validator for non-`fn` constructs + corpus AST construct histogram gate (`richness >= 0.145`) | **566, 567** |
| **P5** | `<think>` scaffold dedup or CoT length collapse (`~178` chars vs `~1,677` chars) | `<think>` share < `20%`, mean `<think>` chars < `1,200`, or `math_replay` < `128` rows | Dedup `<think>` rows ONLY on problem AST (never trace prose); hard gate: `128` replay rows + `mean_think_chars >= 1,400` + Qwen3.5 empty-think prefill parity | **566, 569** |
| **P6** | Step-budget & LR warmup skew after `~40%` corpus shrinkage (`926 -> ~515` steps) | High early grad norms, `final_loss_ema` underfitting (> `0.45`) or tied-embedding collapse (`1/64`) | Scale `--warmup` proportionally (`5%` of total steps), keep `--lora-exclude-lm-head` on small rungs, match token exposure via epoch/step budget | **568, 569** |
| **P7** | `check_leakage_precondition` hardcoded to `heldout_bench` (v1) & `target/dogfood` only | `gate_receipt.json` reports `leakage: passed` while `dogfood_v7` leaks `heldout_bench_v2` or `vox_think` | Expand `check_leakage_precondition` to scan `target/dogfood_v*`, `mens/data/mix_sources/**`, and all manifests (`v1`, `v2`, `vox_think`, `gsm8k_think`, `math500_think`) | **565** |
| **P8** | Jaccard dilution hiding leaked bench code inside verbose `<think>` traces | `assert_no_text_leakage` (`Jaccard >= 0.50`) scores `~0.04` on a 15-token answer inside a 250-token `<think>` block | Switch row-level leakage check to **8-gram containment** (`hit / bench_grams.len() >= 0.50`) after stripping `<think>...</think>`, scanning `response`, `output`, and `messages[*]` | **565** |
| **P9** | Benchmark-targeted synthetic gap-fill overfitting `heldout_bench_v2` / `vox_think` | `v2` jumps `+10pp` solely in targeted categories while disjoint/blind tasks stay flat | Import-boundary test blocking bench manifests from synthesis modules + prompt-to-prompt 5-gram / structural similarity firewall | **567** |
| **P10** | Using `64`-task `heldout_bench_v2_canary` instead of full `166`-task `heldout_bench_v2` on `0.8B` | `2`-item jitter (`3.125%`) trips `max_regression_drop: 0.03` or masks real `+6pp` gain (`power ~41%`) | Mandate full `166`-item `heldout_bench_v2` (~4–6 min on `0.8B`) for Phase 568 gate; retire `64`-item canary to smoke-only | **568** |
| **P11** | `27B` `vox_think` ceiling trap (`128/128` base -> `gains == 0`, `5` losses fails `p=0.03125`) | Small rungs (`0.8B` pre=`3.9%`, `2B` pre=`27.3%`) pass collateral easily via gains, then `27B` (`pre=100%`) fails | Pre-flight `27B` / `9B` trace-length & ceiling-loss audit: require `losses <= 4` when `gains == 0` and enforce verbose step-by-step check-pass traces | **568, 569** |
| **P12** | Confusing `suite_verdict` superiority (`p(gains, losses) < 0.05`) with non-regression + `26.2%` family false-fail | `v7` matches `v6` (`+3` gains, `1` loss) in `40%` less train time but fails superiority gate; or 7-slice union false-fails | Pre-register joint **Intelligence-Efficiency Gate** (`non-inferiority + runtime win` OR `paired superiority`) and monitor `gsm8k_think` (`2B` already at `21L/14G`, `p=0.155`) | **568, 569** |
| **P13** | Single-rung (`0.8B`) capacity blindness misrouting `2B`/`4B` vs `9B`/`27B` | `0.8B` saturates (`0/7` on complex data structures) while `2B`/`4B` unlock gains — or `2B` suffers scale inversion | Two-rung tie-breaker: clear `0.8B` win routes to `retrain small rungs`; neutral `0.8B` + improved parse/typecheck funnel triggers `2B` tie-breaker before touching `9B`/`27B` | **568, 569** |
| **P14** | Applying `v1`-calibrated `min_pass_rate_at_1: 0.25` directly to `heldout_bench_v2` | `0.8B` scores `14.1%` on `v2` (`42/52 = 80.8%` on `v1`) and hard-fails `eval-gates-ladder.yaml` | Keep `eval-gates-ladder.yaml` immutable (`policy_blake3` pin); add dedicated `eval-gates-v96-v2.yaml` with per-rung execution-verified floors | **568, 569** |

---

## 1. Operational & Metal GPU Process Hazards

### P1: Binary / Dylib Overwrite During Active Metal Training (`SIGBUS` Crash)
- **Concrete Failure Mode:** `4B` (`task-27614`) is actively running `./target/release/vox-ml-cli mens train --preset qwen35_4b --data-dir target/dogfood_v6` on Apple Silicon Metal (`STATE.md`). On macOS arm64, overwriting an executing Mach-O binary (`target/release/vox-ml-cli`) or dynamically loaded plugin (`libvox_plugin_mens_candle_metal.dylib`) invalidates kernel vnode code-signing pages on the next page fault, killing the multi-hour training run immediately with `SIGBUS` / `EXC_BAD_ACCESS (Code Signature Invalid)`. Even running a separate GPU probe competes for unified memory (`4B` + `2B` peaked at `22,537 MB` RSS; `0.8B` peaked at `18,031 MB`).
- **Warning Signs:** Any plan task in Phases `565–567` invoking `cargo build --release`, `vox mens`, or `cargo test --features gpu` before `task-27614` exits.
- **Deterministic Automated Guard:**
  1. Phase 565–567 corpus tooling, unit tests, and deduplication verification MUST run strictly on CPU and, if compiling Rust tests, use an isolated build directory (`CARGO_TARGET_DIR=target/v96_cpu_check cargo test -p vox-ml-cli --lib ...` without `--features gpu`).
  2. Before any release build or GPU eval in Phase 565/568, assert zero live `vox-ml-cli` processes (`pgrep -fl vox-ml-cli` returns empty) and acquire the GPU lock file.
- **Enforcing Phase:** **Phase 565** (entry gate) and **Phases 568–569** (GPU execution).

### P2: Run-Directory Clobbering (`--force-restart`) & Stale Item Checkpoints
- **Concrete Failure Mode:** Current ladder runs write directly into unversioned `mens/runs/qwen3.5-{0.8b,2b,4b,9b}` with `--force-restart` (`mens/runs/qwen3.5-0.8b/training_manifest.json:60,87`). Reusing those directories for `dogfood_v7` deletes `dogfood_v6` weights, `telemetry.jsonl`, `eval_local_report.ckpt.jsonl`, and `collateral_damage_report.json` (repeating the incident where `27B` `v5` wiped `27B` `v4`'s run folder). Conversely, omitting `--force-restart` or reusing `.ckpt.jsonl` across verifier edits mixes stale cached completions with fresh ones.
- **Warning Signs:** Launch command passes `--output-dir mens/runs/qwen3.5-0.8b` instead of a corpus-versioned directory, or `eval_local_report.json` shows `cached_items > 0` on a freshly trained adapter.
- **Deterministic Automated Guard:**
  1. Archive or freeze `mens/runs/qwen3.5-{0.8b,2b,4b}` `v6` artifacts (`adapter_sha256`, `benchmark_passatk.json`, `eval_local_report.json`, `collateral_damage_report.json`) into a pinned `v6` baseline manifest in Phase 565 once `4B` finishes.
  2. Route all `dogfood_v7` runs to `mens/runs/qwen3.5-<size>-v7/` (symlink or promote to canonical path only in Phase 569 after all gates pass).
- **Enforcing Phase:** **Phase 565** (snapshot `v6`), **Phase 568–569** (isolated `v7` output dirs).

---

## 2. SFT Deduplication & Tail-Syntax Forgetting Pitfalls

### P3: Parametric-Clone Blindness vs. Unstratified Fuzzy Over-Pruning
- **Concrete Failure Mode:** Inspection of `crates/vox-ml-cli/src/commands/mens/v94_eval_corpus.rs:224` and `contracts/reports/mens-verified-corpus-v2.json` reveals the exact cause of `dogfood_v6`'s bloat:
  - `dogfood_v6` (`3,933` rows) = `verified_vox_codegen_v2.jsonl` (`3,338` rows) + `dogfood_v5` reasoning/replay (`595` rows).
  - Inside `verified_vox_codegen_v2.jsonl`, **`2,109` of `3,338` rows (`63.2%`) come from `v94_synth_exec_verified`** — 10 parametric generators emitting `200–220` instantiations each (`adt_match: 220`, `list_window: 220`, `math_modular: 220`, `sorting_intervals: 220`, `state_machine: 220`, `string_parsing: 209`, `data_structures: 200`, `endpoint_handler: 200`, `matrix_grid: 200`, `multi_fn_module: 200`).
  - `normalize_code_key` (`code.split_whitespace().join(" ")`) only hashes exact token strings, so changing one integer literal (`3` vs `5`) passed all `2,109` clones as "unique". This bloated `0.8B` training from `437` steps (`3.36h`, `final_loss_ema=0.512`) to `926` steps (`5.64h`, `final_loss_ema=0.128` — classic template memorization).
  - **The Opposite Trap in `v7`:** Replacing exact-string dedup with global MinHash / token-Jaccard or embedding cosine dedup across the whole corpus flattens the Zipfian tail: small Vox constructs (`@page`, `workflow`, `action`, `mutation`, `query`, `@test`) share structural boilerplate keywords and get merged/deleted alongside synthetic clones.
- **Warning Signs:** Any single `origin` (`v94_synth_exec_verified`) exceeds `35%` of codegen rows, OR any organic Vox construct category drops below its `dogfood_v4` count after deduplication.
- **Deterministic Automated Guard:**
  1. **Stratified Two-Tier Deduplication:** Never run global unstratified fuzzy dedup. Partition rows by `(task_family, origin, category)` first.
  2. Apply **AST-normalized skeleton hashing** (alpha-renaming local identifiers + normalizing integer/string literals to `<INT>`/`<STR>`) + MinHash Jaccard (`threshold = 0.80`) **strictly within synthetic/template origins** (`v94_synth_exec_verified`, capping each parametric template family to `25–40` maximally diverse AST shapes, cutting `2,109 -> ~350–450` rows).
  3. Exempt verified human/repo-extracted construct rows (`repo_source_pool`, restored `dogfood_v4` non-`fn` constructs) from fuzzy merging — deduplicate organic code on exact normalized code only.
- **Enforcing Phase:** **Phase 566**.

### P4: Standalone-Compiler Filtering Erasing `action`, `workflow`, and `error_correction` (Construct-Richness Cliff)
- **Concrete Failure Mode:** In `mens-verified-corpus-v2.json`, `dogfood_v4` started with `1,902` rows, lost **`895` rows (`47.1%`)** to `dogfood_compile_or_stub_fail`, and emitted only `675` rows. Non-standalone constructs (`action`, `workflow`, `mutation`, `query`, `component`, `page`, and multi-turn `error_correction` / compiler-repair pairs) fail bare single-snippet compilation when stripped of surrounding type/table declarations or repair context. Empirical damage observed in Nov 25 `dogfood_v6` runs:
  - **`2B` Scale Inversion:** `2B` dipped from `42/52` (`80.8%`) -> **`39/52` (`75.0%`)** on `heldout_bench`, scoring **worse than `0.8B` (`42/52`, `80.8%`)** (`mens/runs/qwen3.5-2b/eval_local_report.json:12`).
  - **Zero Workflow Pass:** Both `0.8B` and `2B` scored `0/1` (`0.0%`) on `workflow` (`workflow_fetch_save`), and `0.8B` scored `0/1` on `test`.
  - **Razor-Edge Gate Margin:** On `0.8B` (`v6`), `construct_richness_mean` fell from `0.1392` (`v4`) to **exactly `0.125000`** (`mens/runs/qwen3.5-0.8b/gate_receipt.json:27`) — `0.000` margin above `eval-gates-ladder.yaml`'s blocking `min_construct_richness_mean: 0.125`! A `0.0001` dip blocks promotion.
- **Warning Signs:** `dogfood_v7` category histogram has `< 30` rows in any of `{action, workflow, query, mutation, page, test}` or `< 150` `error_correction` / repair-trace rows; corpus mean AST construct richness `< 0.15`.
- **Deterministic Automated Guard:**
  1. Validate restored `dogfood_v4`/`v5` construct rows using **declaration-context scaffolding** (prepending referenced prelude/schema stubs during verification while supervising only the assistant response) and validate `error_correction` rows by asserting the *before* snippet fails `vox check` with the cited diagnostic and the *after* snippet compiles cleanly.
  2. Hard corpus-manifest gate before training: assert `count(action) >= 25`, `count(workflow) >= 25`, `count(error_correction/repair) >= 150`, and corpus `construct_richness_mean >= 0.150` (restoring safe headroom above the `0.125` eval gate).
- **Enforcing Phase:** **Phase 566** (restoration) and **Phase 567** (gap-fill).

### P5: `<think>` Scaffold Deduplication, CoT Length Collapse & Qwen3.5 Mode-Prefix Bleed
- **Concrete Failure Mode:** Three compounding hazards threaten `<think>` reasoning in `dogfood_v7`:
  1. **Terse CoT Length Collapse (`27B` `v4` Post-Mortem):** When `dogfood_v4` included `120` terse `<think>` traces (`~178` chars mean), `Qwen3.8-27B` learned to truncate its reasoning chain and failed `vox_think` (`122/128` vs `128/128` base, `6` losses / `0` gains, McNemar `p = 0.015625 < 0.05`, `mens/runs/qwen3.8-27b-v4-failed-gate/collateral_damage_report.json:66`). `dogfood_v5` fixed this by replacing them with `467` verbose execution-verified traces (`mean_think_chars = 1,677.4`, `target/dogfood_v5/v5_stats.json:21`).
  2. **Boilerplate Dedup Destruction:** Inspection of `target/dogfood_v5/train.jsonl:1` shows every `vox_reasoning_*` trace begins and ends with identical alignment scaffolding (`"I will follow the code literally and not rely on what the function names suggest..."` / `"Check pass: ... ✓"`). Any text-similarity deduplicator applied to `response` will flag the `467` verbose traces as near-duplicates and prune them!
  3. **Math Replay Margin on `2B` (`gsm8k_think` Near-Miss):** On `dogfood_v6`, `2B` scored `pre = 0.5938 (76/128)` -> `post = 0.5391 (69/128)` on `gsm8k_think` (`21` losses vs `14` gains, `p = 0.155`, `mens/runs/qwen3.5-2b/collateral_damage_report.json:80`). At `35` discordant items, **just 3 additional losses (`24` losses, `11` gains -> `p = 0.0205 < 0.05`) trips a blocking collateral failure**. Over-pruning the `128` `math_replay` rows or shrinking `dogfood_v7` without keeping `math_replay` intact pushes `gsm8k_think` over the cliff.
  4. **Qwen3.5/3.8 Empty-Think Prefill Boundary (`qwen_reasoning.rs:69`):** `Qwen3.5` and `Qwen3.8` do **not** treat `" /no_think"` as a mode switch (`NON_SWITCH_MARKERS`); direct codegen rows rely on prefilling `<think>\n\n</think>\n\n` outside loss (or properly formatted `response_mode`), whereas thinking rows supervise `<think>...\n</think>\n\n<answer>`. Mixing un-prefilled direct answers with thinking prompts teaches the adapter to skip `<think>` (`<slice>_init` regression).
- **Warning Signs:** `think_share_incl_replay` outside `[0.22, 0.30]`, `mean_think_chars < 1,400`, any `<think>` row under `600` chars (except verified math replay if base-matched), or `math_replay_rows < 128`.
- **Deterministic Automated Guard:**
  1. Deduplicate `task_family == "vox_reasoning"` rows **exclusively on normalized user-prompt code block**, never on `<think>` prose.
  2. Pin all `128` `math_replay` rows (`0` dropped) and enforce `think_share_incl_replay` in `[22%, 28%]` (`~500–620` rows in a `2,200`-row `dogfood_v7`), `min_vox_think_chars >= 600`, and `mean_vox_think_chars >= 1,400`.
  3. Assert `0` rows contain empty or unclosed `<think>` tags when `response_mode == "reasoning_trace"`.
- **Enforcing Phase:** **Phase 566** (corpus invariants) and **Phase 569** (`9B`/`27B` preflight).

### P6: Optimizer Step-Budget, Warmup & Tied-Embedding Skew After `~42%` Corpus Compression
- **Concrete Failure Mode:** Shrinking `dogfood_v6` (`3,933` rows -> `926` optimizer steps over `2` epochs at `seq_len=1024, grad_accum=8`) to `dogfood_v7` (`~2,200` rows -> `~518` optimizer steps) alters training dynamics:
  - Fixed `--warmup 30` changes warmup fraction from `3.2%` to `5.8%`, and total gradient updates drop by `44%`. While synthetic clones needed fewer steps, rare restored `v4` constructs (`25–40` rows) only see `2` raw passes in `2` epochs — potentially underfitting tail syntax if learning-rate decay finishes too early.
  - Conversely, raising LR or LoRA `alpha` on `Qwen3.5-0.8B` with tied `lm_head` caused catastrophic collapse (`1/64` at `lr=1.5e-4, alpha=16` and `0/64` at `lr=2e-4`, `mens-canary-0.8b-r64-chunked-v2.json:86`).
- **Warning Signs:** `dogfood_v7` `final_loss_ema > 0.42` (underfit) or `< 0.10` (memorized), or `skip_no_supervised_positions > 0` in `training_skip_stats.json`.
- **Deterministic Automated Guard:**
  1. Keep `--lora-exclude-lm-head` on `0.8B`–`9B` `r16` ladder presets for apples-to-apples comparison with `v6`, scale `--warmup` to `ceil(0.05 * expected_opt_steps)` (`~25` steps), and upsample rare construct slices (`weight: 2.0` for verified `action`/`workflow`/`error_correction` instead of duplicating synthetic `fn` clones) so tail syntax gets sufficient gradient steps inside `2` epochs.
- **Enforcing Phase:** **Phase 566** (tail upsampling cap `<= 2x`) and **Phase 568** (`0.8B` recipe parity).

---

## 3. Benchmark Contamination & Leakage Firewall Traps

### P7: Hardcoded `check_leakage_precondition` Blind Spots (`check_run.rs:109–130`)
- **Concrete Failure Mode:** `crates/vox-ml-cli/src/commands/mens/eval_gate/check_run.rs:108–131` has two severe blind spots today:
  1. `const BENCH_REL: &str = "mens/data/heldout_bench/manifest.json";` — It **only** checks the `52`-item `v1` benchmark! It never checks `mens/data/heldout_bench_v2/manifest.json` (`166` tasks), `heldout_bench_v2_canary/manifest.json` (`64` tasks), or the three `128`-item collateral slices (`vox_think`, `gsm8k_think`, `math500_think`).
  2. `corpus_dirs` is hardcoded to `vec![root.join("mens/data"), root.join("target/dogfood")]` using non-recursive `std::fs::read_dir(dir)` (`leakage.rs:442`). It **never scans** `target/dogfood_v4`, `target/dogfood_v5`, `target/dogfood_v6`, `target/dogfood_v7`, or `mens/data/mix_sources/*.jsonl`! Even if `dogfood_v7` contained all `166` `heldout_bench_v2` answers verbatim, `vox mens eval-gate` would print `✓ leakage: no bench-answer / corpus-completion n-gram overlap detected`!
- **Warning Signs:** `gate_receipt.json` reports `leakage: passed` in `< 50ms` without reading `run_dir`'s `training_manifest.json` `train_file` path (`target/dogfood_v7/train.jsonl`).
- **Deterministic Automated Guard:**
  1. Update `check_leakage_precondition` (and standalone corpus firewall CLI/test) to resolve `train_file` directly from `run_dir/training_manifest.json` **plus** recursively scan `mens/data/mix_sources/` and `target/dogfood_v7/`.
  2. Check against **every active benchmark**: `heldout_bench` (`52`), `heldout_bench_v2` (`166`, which supersets `canary`), `vox_think` (`128`), `gsm8k_think` (`128`), and `math500_think` (`128`).
  3. Prove with a mutation unit test: plant one `heldout_bench_v2` answer and one `vox_think` program into a temp `dogfood_v7/train.jsonl` referenced by `training_manifest.json` and assert `check_run` returns `passed: false, block: true`.
- **Enforcing Phase:** **Phase 565** (must land before Phase 566/567 writes `dogfood_v7`).

### P8: Jaccard Dilution Hiding Leaked Bench Answers Inside Verbose `<think>` Traces
- **Concrete Failure Mode:** In `crates/vox-ml-cli/src/commands/mens/eval_gate/leakage.rs:498`, `assert_no_text_leakage` computes **symmetric Jaccard** (`|A ∩ B| / |A ∪ B| >= 0.50`) over word 8-grams of the entire completion string. As `leakage.rs:537` itself admits for source files, Jaccard dilutes toward `0` whenever a short benchmark answer (`~12–25` tokens, e.g., `string_is_rotation` in `heldout_bench_v2/manifest.json:82` has `24` tokens = `17` 8-grams) is embedded inside a `300`-token `<think>...</think>` completion (`17 / 300 = 0.056 << 0.50`!). Furthermore, `CompletionRow` (`leakage.rs:365`) only inspects `response`, `completion`, and `vox_code` — ignoring `output` and `messages[*].content` if `response` is absent.
- **Warning Signs:** `max_8gram_jaccard` on `<think>` rows stays artificially tiny (`< 0.10`) even when prompts/programs closely resemble eval items.
- **Deterministic Automated Guard:**
  1. Extract text from **all** candidate fields (`response`, `output`, `completion`, `vox_code`, and assistant/user turns in `messages`).
  2. Compute **both** post-`</think>` answer Jaccard **and** full-row **8-gram containment** (`|bench_grams ∩ row_grams| / |bench_grams| >= 0.50`, matching `leaked_bench_task_contained` at `leakage.rs:542`) against bench `answer` and bench `description` prompts (`>= 0.65` containment on task-specific prompt body after stripping generic `"Write a Vox function..."` headers).
- **Enforcing Phase:** **Phase 565**.

### P9: Indirect Contamination via Benchmark-Targeted Gap-Fill & `vox_think` Loss Mining
- **Concrete Failure Mode:** `dogfood_v6` already includes `133` `humaneval_vox_training_eligible` rows (`mens-verified-corpus-v2.json:38`) alongside `31` held-out `humaneval-vox` tasks in `heldout_bench_v2`. If Phase 567 authors gap-fill tasks by reading the exact `heldout_bench_v2` failing task descriptions (`matrix_col_sums`, `char_histogram`, `is_valid_ipv4`, `balanced_multi_brackets`) and writing near-isomorphic clones (e.g., `is_valid_ipv6_hextet` or `matrix_diag_sums` with identical loop structure), n-gram checks pass (`< 0.50`), `heldout_bench_v2` spikes artificially, and real-world generalization fails (the classic "rephrased MMLU" contamination trap). Similarly, `dogfood_v5` already designed its 3 `<think>` families around `27B` `v4`'s 6 `vox_think` misses — further tuning against `mens/data/vox_think` turns a held-out collateral slice into a validation set.
- **Warning Signs:** Gap-fill rows match `heldout_bench_v2` helper signatures or AST call-graphs (`0.35 <= 8-gram containment < 0.50`), or gains appear exclusively on targeted subcategories while `humaneval-vox` (`31` held-out tasks) stagnates.
- **Deterministic Automated Guard:**
  1. **Code-Level Import Firewall:** Phase 567 gap-fill synthesis modules/scripts MUST NOT read `mens/data/heldout_bench*` or `mens/data/*_think` (except invoking the boolean reject-only `leaked_bench_task_contained` gate at write time).
  2. **AST / Sub-Threshold Neighbour Audit:** Emit `dogfood_v7_leakage_audit.json` recording the top-1 nearest benchmark task (`v1`, `v2`, `vox_think`) by 5-gram containment for every corpus row; quarantine and manually/automatically reject any synthetic gap-fill row with `5-gram containment >= 0.35`.
  3. Report `heldout_bench_v2` performance **disaggregated** between targeted construct families and untouched held-out `humaneval-vox` (`31` items).
- **Enforcing Phase:** **Phase 567**.

---

## 4. Statistical Gates, Canary Noise & Adaptive Ladder Routing

### P10: Why Phase 568 MUST Score Full `166`-Task `heldout_bench_v2` on `0.8B` (Not `64`-Task Canary)
- **Concrete Failure Mode:** Using `64`-item `heldout_bench_v2_canary` to decide whether `dogfood_v7` improved intelligence vs `dogfood_v6` guarantees high decision error from three compounding mathematical defects:
  1. **Quantization vs. `max_regression_drop` (`0.03`):** On `n = 64`, `1` task = **`1.5625%`**, so a **2-task fluctuation (`2/64 = 3.125%`) exceeds `max_regression_drop: 0.03`** (`eval-gates-ladder.yaml:11`) and triggers a false hard-block! On `n = 166`, `1` task = **`0.6024%`** (`2.59x` finer resolution), requiring **`5` tasks (`3.01%`)** to hit `3.0%`.
  2. **Underpowered McNemar & Wide Wilson CIs:** At `0.8B`'s current `v2` pass rate (`~14–20%`) and `~20%` paired discordance between `v6` and `v7` adapters:

| Metric / Property | `heldout_bench_v2_canary` (`n = 64`) | Full `heldout_bench_v2` (`n = 166`) | Practical Consequence |
|---|---|---|---|
| **Single-item step (`1 / n`)** | **`1.56%`** | **`0.60%`** | `2` items on canary (`3.13%`) trips `3%` regression gate; `166` absorbs `<= 4` items of noise |
| **95% Wilson CI half-width (at `p = 0.15`)** | **`±8.8 pp`** (`[7.9%, 24.6%]`) | **`±5.4 pp`** (`[10.4%, 20.3%]`) | Canary error bars are wider than the entire base-to-adapter gain (`+9.4 pp`) |
| **Smallest subcategory size** | `n = 4` (`endpoint_handler`, `state_machine`) | `n = 10–31` | `0/4 -> 1/4` (`+25 pp`) is pure binomial noise |
| **Exact McNemar power (`+8 pp` true gain, `d = 0.20`, `α = 0.05`)** | **`~31%`** (misses `69%` of real wins!) | **`~68%`** (`> 2.1x` detection power) | Canary falsely declares real corpus improvements "no gain" `2/3` of the time |
| **Exact McNemar power (`+10 pp` true gain, `d = 0.20`, `α = 0.05`)** | **`~44%`** (worse than coin flip) | **`~84%`** (meets standard `80%` power bar) | Full `166` reliably detects a `+10 pp` (`~17`-item) corpus lift |
| **Measured `0.8B` Metal eval wall time** | `~2.0–3.4 min` (`205s` cold at `512` tok) | **`~4–6 min`** (`< 2%` of `5.6h` `0.8B` train!) | Saving `~2.5 minutes` after a `3.5–5.6 hour` training run is a false economy |

  3. **Nested Subset Double-Dipping:** `heldout_bench_v2_canary` (`64` items) is a deterministic stratified subset of `heldout_bench_v2` (`166` items, `v94_eval_corpus.rs:162`). Screening on `64` and "confirming" on `166` tests the same `64` items twice (optional stopping), inflating Type-I false positives unless restricted to the `102`-item disjoint remainder.
- **Warning Signs:** Any Phase 568 gate script or plan passing `--bench mens/data/heldout_bench_v2_canary` for routing decisions instead of `--bench mens/data/heldout_bench_v2`.
- **Deterministic Automated Guard:**
  1. Phase 568 scores **both** `0.8B (v6)` and `0.8B (v7)` directly on the **full `166`-item `mens/data/heldout_bench_v2`** (plus the `52`-item `heldout_bench` v1 for legacy `construct_richness_mean` / `workflow` continuity).
  2. Restrict `heldout_bench_v2_canary` (`64`) strictly to mid-training sanity checks or `<= 15 min` step-capped plumbing smoke tests, never corpus or ladder routing.
- **Enforcing Phase:** **Phase 568**.

### P11: The `27B` Ceiling-Asymmetry McNemar Trap (`pre = 1.0` Means `5` Losses = Hard Fail)
- **Concrete Failure Mode:** Exact one-sided McNemar (`mcnemar_one_sided_p(losses, gains)` in `crates/vox-eval/src/reasoning_slice.rs:80`) behaves radically differently at the bottom vs. the top of the model ladder:
  - **On `0.8B` (`v6`):** Base `vox_think` accuracy is `3.9%` (`5/128`). Even with `4` losses (80% of base's correct items lost!), the adapter gained `19` items (`20/128 = 15.6%`), yielding `p = 0.9998` (easy PASS).
  - **On `2B` (`v6`):** Base `vox_think` is `27.3%` (`35/128`); adapter had `18` losses offset by `35` gains (`p = 0.9937`).
  - **On `27B` (`v4`):** Base `vox_think` is **`100.0%` (`128/128` ceiling!)** (`mens/runs/qwen3.8-27b-v4-failed-gate/collateral_damage_report.json:69`). When `pre == 1.0`, **`gains` is mathematically locked to `0` (`gains == 0`)**! Every single adapter slip is an uncompensated discordant loss:
    - `4` losses (`124/128 = 96.9%`): `p = 0.5^4 = 0.0625` (barely passes `α = 0.05` by 1 item!)
    - **`5` losses (`123/128 = 96.1%`): `p = 0.5^5 = 0.03125 < 0.05` -> HARD FAIL!**
    - `6` losses (`122/128 = 95.3%`, actual `27B` `v4` result): `p = 0.5^6 = 0.015625 < 0.05` -> **HARD FAIL!**
  - **Crucial Pitfall:** Passing `vox_think` on `0.8B`, `2B`, and `4B` **cannot detect ceiling fragility on `9B`/`27B`**, because small models mask reasoning-format degradation behind net gains on easy items!
- **Warning Signs:** `0.8B` or `2B` `vox_think` passes overall while losing `>= 4` of the specific items the base model got right, OR adapter `<think>` completion token length on `vox_think` drops by `> 25%` relative to the base model.
- **Deterministic Automated Guard:**
  1. In Phase 568 (`0.8B` collateral eval), inspect **conditional base-correct retention** (`losses / base_correct`) and **adapter-vs-base median `<think>` char length ratio** (`>= 0.75` on `vox_think`), not just net McNemar `p`.
  2. Before launching full `27B` training in Phase 569, verify `9B` (whose base `vox_think` sits near ceiling) achieves `losses <= 3` on `vox_think` and `0` truncation-induced non-answers at `max_tokens = 2048`.
- **Enforcing Phase:** **Phase 568** (early diagnostic) and **Phase 569** (`9B` -> `27B` gate).

### P12: Superiority vs. Non-Inferiority Confusion & `26.2%` Family-Wise False-Fail Risk
- **Concrete Failure Mode:** Two statistical pitfalls in `vox-eval`:
  1. **Wrong Null Hypothesis on `v7` vs `v6`:** `suite_verdict` (`crates/vox-eval/src/suite_report.rs:195`) tests **strict superiority** (`mcnemar_one_sided_p(gains, losses) < 0.05`). `dogfood_v7` shrinks corpus rows by `~40%` (`~40%` faster training across every rung!). If `dogfood_v7` achieves `+4` gains and `1` loss (`+1.8 pp` higher pass@1 on `166` items *plus* `40%` wall-clock speedup!), strict superiority gives `p = 0.1875 >= 0.05` and **falsely rejects `dogfood_v7`**! Superiority is right for `adapter vs zero-shot base`, **wrong** as a sole blocker for `deduplicated v7 vs bloated v6`.
  2. **7-Test Family-Wise False-Fail Bound (`26.2%`):** `collateral_damage_report.json` runs **7 simultaneous unadjusted `@ alpha = 0.05` tests** (`gsm8k_think`, `gsm8k_think_init`, `math500_think`, `math500_think_init`, `vox_think`, `vox_think_init`, plus `pooled_accuracy`), reporting `family_false_fail_bound: 0.262` (`26.2%` union bound; ~`14–18%` actual false-rejection probability across 3 independent slices under `H_0`!). Across 5 ladder rungs (`0.8B, 2B, 4B, 9B, 27B`), the chance of at least one spurious slice rejection under pure noise exceeds **`50%`**, and `2B` `v6` `gsm8k_think` is already at `p = 0.155` (`21` losses, `14` gains).
- **Warning Signs:** An adapter with positive `pooled` net gains (`gains > losses`) fails a single noisy slice at `0.03 < p < 0.05`, or `v7` is rejected despite matching `v6` accuracy in half the optimizer steps.
- **Deterministic Automated Guard:**
  1. Define Phase 568's **Intelligence-vs-Speed Gate** (`v7` vs `v6` on `166`-item `heldout_bench_v2`) as a **two-zone paired decision rule**:
     - **Hard Reject (Regression):** `mcnemar_one_sided_p(losses_v7_vs_v6, gains_v7_vs_v6) < 0.10` OR raw drop `> 3` items (`> 1.8%` on `166`) OR `construct_richness_mean < 0.135` OR any collateral slice `p < 0.05`.
     - **Clear Intelligence Win (`retrain small rungs`):** `gains_v7_vs_v6 - losses_v7_vs_v6 >= +6` items (`+3.6 pp` on `166`) OR `mcnemar_one_sided_p(gains, losses) < 0.10`, WITH zero collateral regressions.
     - **Efficiency Parity + Construct Recovery:** Net delta in `[-2, +5]` items on `166` WITH `>= 35%` step/wall-time reduction AND restored `workflow`/`action` pass rate `>= v4` -> proceed to `2B` tie-breaker (`P13`).
  2. Do **not** edit `eval-gates-ladder.yaml` (`policy_blake3` must stay `dcb08185...` for Hub receipt compatibility), and never re-run a failed deterministic (`temperature = 0.0`) slice hoping for a different `p`-value.
- **Enforcing Phase:** **Phase 568** and **Phase 569**.

### P13: Single-Rung (`0.8B`) Capacity Blindness in Adaptive Routing (`retrain small rungs` vs `confirm against 9B & 27B`)
- **Concrete Failure Mode:** `Qwen3.5-0.8B` has fundamental parameter-capacity ceilings on multi-hop algorithms (`0/7` on `data_structures`, `0/6` on `matrix_grid`, `0/6` on `string_parsing` in `mens-canary-0.8b-before-after-v2.json:44–50`). Two opposite routing mistakes occur if Phase 568 relies naively on `0.8B` pass@1 alone:
  1. **False Negative on Gap-Fill:** Gap-fill rows for harder data structures / stateful workflows teach syntax (`compile_pass` rises `+15 pp` on `0.8B`) while `0.8B` still misses final multi-invariant assertions (`pass_exec` moves only `+2` items), whereas `2B`/`4B`/`9B` have the capacity to convert that cleaner syntax directly into `+10–15 pp` execution gains. Aborting `v7` from flat `0.8B` `pass_exec` throws away high-signal data.
  2. **Skipping `2B` When `2B` Has a Known `v6` Regression:** `2B` (`v6`) currently suffers scale inversion (`39/52 = 75.0%` < `0.8B`'s `42/52 = 80.8%`) and `gsm8k_think` erosion (`69/128` vs `76/128` base). Routing straight to `9B`/`27B` without fixing `2B` leaves a broken `2B` rung on the ladder; conversely, retraining `9B`/`27B` (~12–30h GPU) before confirming `2B`/`4B` didn't regress wastes days of Metal compute.
- **Warning Signs:** `0.8B` `compile_rate` and `construct_richness_mean` jump significantly on `dogfood_v7` while `0.8B` `pass@1` moves `< 3` items; or `2B` (`v6`) remains below `0.8B` (`v6`) on `heldout_bench_v2`.
- **Deterministic Automated Guard:**
  1. **Inspect the Full Failure Funnel on `0.8B` (`166` items):** Track `(parse_pass, typecheck_pass, anti_stub_pass, exec_pass)` paired deltas, not `exec_pass` alone.
  2. **Deterministic Adaptive Routing Tree (Phase 568 -> Phase 569):**
     - **Branch A (`RETRAIN_SMALL_THEN_CONFIRM_LARGE`):** If `0.8B (v7)` beats `0.8B (v6)` on `heldout_bench_v2` (`166` items) by `>= +5` net items (`+3.0 pp`) OR fixes `2B`/`4B` construct gaps (`compile+typecheck` gain `>= +8` items with `exec_pass >= v6`) -> retrain small rungs (`2B`, and `4B` if `4B v6` shows the same `v6` construct dip), verify `2B (v7) > 0.8B (v7)` (eliminating scale inversion), then confirm on `9B` and `27B`.
     - **Branch B (`TIEBREAKER_2B_FIRST`):** If `0.8B (v7)` is neutral (`[-2, +4]` items on `166`) because of `0.8B` capacity saturation, run `2B (v7)` (~3.5h after `40%` dedup) before deciding on `4B`/`9B`/`27B` — because `2B (v6)` already regressed (`39/52`) and is the highest-leverage capacity sensor.
     - **Branch C (`CONFIRM_9B_27B_DIRECT`):** Only if `0.8B`, `2B`, and `4B` `v6` baselines already meet monotonic scaling (`0.8B < 2B < 4B`) on `heldout_bench_v2` AND `0.8B (v7)` proves parity at `~40%` lower step count with higher `<think>` / construct fidelity -> skip redundant `2B`/`4B` retrains and advance to `9B` -> `27B` confirmation.
     - **Branch D (`HALT_AND_FIX_CORPUS`):** If `0.8B (v7)` regresses (`<= -3` net items on `166` or any collateral `p < 0.05`), halt GPU ladder immediately and fix `dogfood_v7` mix weights in CPU-only iteration.
- **Enforcing Phase:** **Phase 568** (decision) and **Phase 569** (execution).

### P14: Benchmark Policy & Threshold Mismatch (`v1` `0.25` Floor vs. `v2` Execution Rates)
- **Concrete Failure Mode:** `mens/config/eval-gates-ladder.yaml` sets `min_pass_rate_at_1: 0.25` (`block: true`) and reads `benchmark_passatk.json` + `eval_local_report.json` in `run_dir`. On `52`-item compile-only `heldout_bench` (`v1`), `0.8B` scores `0.808` (`42/52`), passing `0.25` easily. On `166`-item execution-verified `heldout_bench_v2`, `0.8B` scores `~0.14–0.22` (`mens-canary-0.8b-before-after-v2.json:37`, `mens-execution-eval-rescore-v2.json:81`). Writing `heldout_bench_v2`'s output into `run_dir/benchmark_passatk.json` overwrites the `v1` artifact and causes `vox mens eval-gate` (`eval-gates-ladder.yaml`) to **hard-fail `0.8B`** (`0.18 < 0.25`), tempting operators to pass `--allow-ungated` or edit `eval-gates-ladder.yaml` (which breaks `policy_blake3` parity across all published Hub receipts!).
- **Warning Signs:** `eval-local --bench mens/data/heldout_bench_v2` invoked with `-o <run_dir>/eval_local_report.json` (clobbering the `v1` gate file) instead of `-o <run_dir>/eval_local_v2_report.json`.
- **Deterministic Automated Guard:**
  1. Write `heldout_bench_v2` (`166`-item) outputs to dedicated filenames (`eval_local_v2_report.json`, `benchmark_v2_passatk.json`, `baseline_v2_passatk.json`), preserving `eval_local_report.json` / `benchmark_passatk.json` for `eval-gates-ladder.yaml` compatibility.
  2. Never edit `mens/config/eval-gates-ladder.yaml` in place (`policy_blake3 = dcb081856e2fa4c8395b157c04a907c4336dea66c6a5c1de95d71674a4ce1a55` stays untouched); enforce `heldout_bench_v2` paired gates via a separate `mens/config/eval-gates-v96-v2.yaml` policy or `suite_report.heldout_bench_v2.json`.
- **Enforcing Phase:** **Phase 568** and **Phase 569**.
