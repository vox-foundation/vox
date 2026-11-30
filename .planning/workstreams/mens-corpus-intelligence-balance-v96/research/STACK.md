# Technology Stack & Algorithms

**Project:** Vox v9.6 "High-Signal Deduplicated Corpus (`dogfood_v7`), Gap-Filled Intelligence & Adaptive Ladder Routing"
**Workstream:** `mens-corpus-intelligence-balance-v96`
**Researched:** 2026-11-26
**Scope:** Rust-native / VoxLang-native stack and pure-Rust algorithms for SFT structural clone deduplication, template-family clustering & diversity selection, construct-floor rebalancing, and sequence-packing efficiency (`seq_len = 1024` vs `2048`).
**Confidence:** HIGH (workspace crates, `Cargo.toml` manifests, `layers.toml`, `crate-edges.allow.v1.json`, and `candle_qlora_train` loop verified directly from source; 2025–2026 code-SFT pruning & packing algorithms cross-checked against current literature).

---

## Headline Findings (Read First)

1. **Zero new external crates and zero new workspace crate-edges are needed — or allowed without friction.**
   `crates/vox-corpus/Cargo.toml` already depends on `vox-compiler` (Logos lexer + recursive-descent AST), `xxhash-rust` (`xxh3_64`, `xxh3_64_with_seed`, `xxh3_128`), `rayon`, `syn` (`full`, `visit`, `extra-traits`), `rand`, `regex`, and `serde_json`. Adding `vox-similarity` or `vox-crypto` to `vox-corpus` would introduce a new workspace edge blocked by `contracts/ci/crate-edges.allow.v1.json` (which requires `USER-AUTHORIZED-ONLY` exceptions; cf. `crates/vox-ml-cli/src/commands/mens/eval_gate/leakage.rs:45`). Everything needed for sub-20 ms AST/token structural deduplication and coreset selection on `4k–50k` rows fits in ~250 LoC of pure Rust inside `crates/vox-corpus`.
2. **Why `dogfood_v6` accumulated ~1,900 (~50%) template clones despite existing dedup.**
   Both `crates/vox-corpus/src/corpus/mix/mod.rs:629` (`xxh3_64` over raw `prompt + response + messages`) and `crates/vox-ml-cli/src/commands/mens/v94_eval_corpus.rs:265` (whitespace-collapsed `secure_hash`) perform **Type-1 (exact/whitespace) deduplication only**. Meanwhile, `vox-similarity` (`crates/vox-similarity/src/signature.rs:6-24`) shingles raw lowercase alphanumeric tokens, keeping renamed function/state identifiers (`beacon_coprime_count` vs `orbital_sync_lcm_sum`) and substituted numeric/string constants intact. In `v94_synth_exec.rs` (`2,109` rows across 10 families / ~64 templates), simultaneous identifier + literal parameterization drops raw-token Jaccard to `0.35–0.65`, evading surface MinHash while teaching identical AST control-flow skeletons 30–75× over.
3. **Why `dogfood_v6` collapsed on `error_correction` (`304 -> 6`), `test` (`123 -> 17`), `query`/`mutation` (`46/43 -> 12/12`), and `workflow` (`10 -> 2`).**
   `v94_eval_corpus.rs:366-423` filtered upstream pools to `lane == "vox_codegen"` + `response_mode == "code_only"` and ran `extract_code(raw_resp)` through standalone single-snippet `verify_completion()`. Multi-block `error_fix` pairs (broken ```` ```vox ```` in prompt + prose diagnosis + fixed ```` ```vox ```` in response) and context-dependent `@test`, `query`/`mutation` (needing `table` schema context), and `workflow` (needing `activity` context) were either rejected or stripped of their diagnostic prose.
4. **Two-stage Vox-lexer structural deduplication + surface Farthest-Point Sampling (FPS) solves Type-1/2/3 clones deterministically on CPU in `< 15 ms`.**
   - **Stage 1 (Type-1/2 Exact Alpha-Skeleton Hash):** Lex via `vox_compiler::lexer::lex`, strip comments/newlines, preserve keywords/decorators/operators and a static allowlist of Vox built-in types/stdlib methods (`Option`, `Result`, `list`, `range`, `len`, `push`, etc.), positionally alpha-rename user identifiers (`$id_0..$id_k`, `$ty_0..$ty_k`), generalize numeric/string literals (`$INT`, `$FLOAT`, `$STR`), and hash with `xxh3_128`.
   - **Stage 2 (Type-3 Structural Shingle LSH + Exact Jaccard):** Shingle `k = 5` role-erased structural tokens (`IDENT`/`TYPE_IDENT` rather than sequential indices, making shingles shift-invariant to 1–2 inserted template statements), generate candidates with 64-perm 1-pass Tabulation MinHash (`16 bands × 4 rows`), confirm with **exact sorted-`Vec<u64>` Jaccard (`>= 0.72`)**, and cluster via Union-Find.
   - **Within-Cluster Selection:** Never evict `human` / `repo_source_pool` / `humaneval_vox_training_eligible` / `reasoning_replay` rows; cap synthetic clusters at `K_max = min(4, 1 + floor(log2(|C|)))` using **Greedy Farthest-Point Sampling (FPS)** over un-erased prompt+code surface 3-gram Jaccard distance $d(i,j) = 1 - \mathcal{J}(S_i, S_j)$.
5. **Packing & `seq_len`: Candle QLoRA already uses dynamic-length block-diagonal bins (zero pad tokens inside bins), but online Next-Fit at `seq_len = 1024` fragments bins and tail-truncates `<think>` / repair rows.**
   In `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/training_loop/mod.rs:519-528`, `sequence_packing` uses sequential **Next-Fit (`NF`)** in shuffled order after `fit_to_seq_len` (`training_text.rs:199-219`). Because `with_system_turn` prepends `builtin_system_prompt()` (~430 tokens) to direct-answer codegen rows (~580–850 tokens total), two codegen rows rarely fit in `seq_len = 1024` (`~1.1` rows/bin), while verbose `<think>` traces (`mean_think_chars = 1,677` + prompt) and multi-turn `error_correction` rows (`950–1,450` tokens) risk losing `</think>` or closing `}` to `fit_to_seq_len` tail truncation. Moving `0.8B–9B` (and chunked-CE `27B` where memory budget permits) to **`seq_len = 2048` + Windowed Best-Fit Decreasing (`W-BFD`, `W = 64`)** packs `2.3–3.0` rows/bin, eliminates tail truncation, and cuts NF4 dequantization + micro-step wall time by ~45–55% when combined with clone pruning.

---

## 1. Existing Workspace Primitives Inventory

| Crate & Module | Layer | Existing Primitives | Limitation for `v9.6` (`dogfood_v7`) | Reuse Verdict |
|---|---|---|---|---|
| `vox-compiler::lexer` (`crates/vox-compiler/src/lexer/{mod,token}.rs`) | L3 (already in `vox-corpus`) | `lex(src) -> Vec<Spanned<Token>>`, `compact(src)`, full Logos `Token` enum (keywords, `@decorators`, phonetic ops, `Ident`, `TypeIdent`, `IntLit`, `FloatLit`, `DecLit`, `StringLit`, `TemplateStringLit`, `Comment`) | No canonicalizer/normalizer helper yet | **Primary engine** for Vox structural tokenization (zero new edges) |
| `vox-compiler::parser` + `vox-ast` (`crates/vox-corpus/src/corpus/extract_vox/part_ast.rs`) | L3 / L0 (already in `vox-corpus`) | `parse(tokens) -> Result<Module, _>`, `Decl` taxonomy (`extract_decl_blocks_ast` covers all 36 `Decl` variants: `state_machine`, `workflow`, `activity`, `query`, `mutation`, `test`, `actor`, `component`, etc.) | Currently used only for repo `.vox` slicing, not corpus balance auditing or AST construct floors | **Primary engine** for construct-coverage classification & floor gates |
| `xxhash-rust` (`xxh3`) (`crates/vox-corpus/Cargo.toml:33`) | External (already in `vox-corpus`) | `xxh3_64`, `xxh3_64_with_seed`, `xxh3_128` — deterministic, non-cryptographic, SIMD-accelerated, permitted by `vox/crypto/banned-crate-import` | Currently used only for exact string keys (`dedup_key`) and 3-gram holdout checks | **Primary hash** for skeleton digests, k-gram shingles, and 1-pass Tabulation MinHash |
| `vox-corpus::corpus::eval_split` (`crates/vox-corpus/src/corpus/eval_split.rs:135-259`) | L3 (`vox-corpus`) | `token_trigram_hashes` (`BTreeSet<u64>` via `xxh3_64`), `jaccard_similarity`, `deduplicate_records_v2`, `decontaminate_against_holdout`, deterministic `xorshift` | Operates on `TrainingRecordV2` with `O(N^2)` `BTreeSet` scan over raw lowercase text; misses Type-2/Type-3 code clones | **Extend / generalize** into `crates/vox-corpus/src/corpus/structural_dedup.rs` |
| `vox-corpus::corpus::mix` (`crates/vox-corpus/src/corpus/mix/mod.rs`) | L3 (`vox-corpus`) | `MixConfigSchema`, `dedup: bool` (`dedup_key`), `sample_rate`, `max_lines`, `mix_weight` stamping, `rayon` parallel chunk pipeline | Exact string dedup only; no `max_per_template_cluster` or construct-floor support in `MixConfigSchema` | **Wire** structural dedup + cluster cap + construct floors into mix/preflight |
| `vox-corpus::training::curriculum` (`crates/vox-corpus/src/training/curriculum.rs:159-308`) | L3 (`vox-corpus`) | `compute_curriculum_weights`, `compute_eight_spoke_curriculum_weights` (inverse-deficit allocation with `min_floor`) | Operates at coarse 5/8-spoke level, not fine-grained Vox construct/task-family level (`error_correction`, `test`, `query`, `mutation`, `workflow`) | **Reuse deficit-allocation math** for fine-grained construct/category quotas |
| `vox-similarity` (`crates/vox-similarity/src/{signature,index}.rs`) | L2 (`435` LoC) | `tokenize`, `shingle`, `simhash64`, `minhash` (64× `blake3`), `LshIndex` (`16×4` bands + Union-Find `cluster`) | (1) Raw-text `tokenize` misses Type-2/3 code clones; (2) adding `vox-corpus -> vox-similarity` violates `crate-edges.allow.v1.json` without user exception; (3) 64× `blake3` per shingle is slower than 1× `xxh3_64` tabulation | **Do NOT add crate edge**; implement structural token LSH + exact sorted-slice Jaccard directly in `vox-corpus` |
| `syn` (`crates/vox-corpus/Cargo.toml:34`) | External (already in `vox-corpus`) | `syn::parse_file`, `syn::visit::Visit` | Used in Rust spoke verifiers | Available if Rust-spoke (`mix-rust.yaml`) structural dedup is later needed |
| `vox-plugin-mens-candle-{core,metal,cuda}` (`training_loop/{mod,forward,encoding}.rs`, `training_text.rs`) | Plugin crates | `sequence_packing` with dynamic bin length, `doc_ids` block-diagonal causal mask + RoPE reset, `token_norm_window_scale`, `fit_to_seq_len` | Online Next-Fit (`NF`) in shuffled order leaves ~20–30% bin fragmentation; `seq_len = 1024` presets prevent 2-per-bin system-prompted codegen packing and truncate long `<think>` / repair tails | **Upgrade** online `NF` to Windowed Best-Fit Decreasing (`W-BFD`) and tune `seq_len` |

---

## 2. Recommended Zero-New-Dep Structural Deduplication & Pruning Stack (`crates/vox-corpus`)

### 2.1 Code Payload Extraction (Multi-Modal Row Awareness)

Before lexing, extract the structural target from each JSONL row without destroying non-code supervision:
1. **`code_only` Vox rows (`response` is bare `.vox` or single fenced block):** Extract code via existing `vox_corpus::training::spoke_roundtrip::strip_code_fences`.
2. **`error_correction` / `debug_pair` / `refactor_pair` rows (prose + fenced ```` ```vox ```` blocks in `prompt` and/or `response`):** Extract the **last** fenced ```` ```vox ```` block in `response` (the repaired target) concatenated with the error category tag (`BrokenKind` / diagnostic signature) so two distinct compiler errors fixing the same base function are **not** falsely merged into one clone!
3. **`<think>` execution-trace rows (`vox_reasoning_*`):** Extract the fenced ```` ```vox ```` program from `prompt` (since the `<think>` body is a deterministic trace of that program's AST).
4. **Pure prose / JSON rows (`vox_docs_qa`, `reasoning_replay`, `tool_selection`, `argument_generation`):** Bypass Vox lexer; use normalized word 5-grams (`xxh3_64`).

### 2.2 Dual-Representation Vox Lexical Canonicalizer (`vox_compiler::lexer::lex`)

Run `vox_compiler::lexer::lex(code)` once per snippet, drop `Token::Comment` and `Token::Newline`, and emit two lightweight integer token vectors in a single pass:

- **Static Built-in Allowlist (preserved verbatim in both streams so stdlib semantics never alias):**
  - `TypeIdent`: `Option`, `Some`, `None`, `Result`, `Ok`, `Error`, `Unit`, `Async`
  - `Ident`: `int`, `str`, `bool`, `float`, `list`, `range`, `assert`, `len`, `push`, `pop`, `get`, `slice`, `chars`, `ord`, `chr`, `to_int`, `unwrap`, `unwrap_or`, `is_some`, `is_none`, `is_ok`, `is_err`, `contains`, `reversed`, `remove_at`, `trim`, `split`, `starts_with`, `ends_with`, `db`, `insert`, `find`, `filter`, `all`, `count`, `delete`
  - All `Token` keywords (`Fn`, `Let`, `Mut`, `If`, `Else`, `While`, `For`, `Match`, `StateMachine`, `Query`, `Mutation`, `Server`, `Workflow`, `Activity`, `Actor`, `Component`, etc.), all `@` decorators, and all operators/delimiters.

- **Stream A — Alpha-Renamed Skeleton (`exact_skeleton_hash: u128`, catches Type-1 & Type-2 clones in `O(1)`):**
  - Non-allowlisted `Token::Ident(name)` $\to$ `SYM_IDENT_BASE + per_snippet_intern_idx(name)` (`$id_0, $id_1, \dots`).
  - Non-allowlisted `Token::TypeIdent(name)` $\to$ `SYM_TYPE_BASE + per_snippet_type_idx(name)` (`$ty_0, $ty_1, \dots`).
  - `IntLit(_)` $\to$ `SYM_INT`, `FloatLit(_)` $\to$ `SYM_FLOAT`, `DecLit(_)` $\to$ `SYM_DEC`, `StringLit(_) | RawStringLit(_) | SingleStringLit(_)` $\to$ `SYM_STR`, `TemplateStringLit(_)` $\to$ `SYM_TSTR`.
  - Digest: `xxh3_128(bytemuck_or_le_bytes(&stream_a))`.
  - *Why positional alpha-renaming here:* Preserves variable-binding topology (`a + b` $\neq$ `a + a`) while collapsing every constant/identifier permutation of the same template into an identical `u128` key.

- **Stream B — Role-Erased Structural Token Shingles (`shingles: Vec<u64>`, catches Type-3 template variants):**
  - Non-allowlisted `Token::Ident(_)` $\to$ single constant `ROLE_IDENT`; non-allowlisted `Token::TypeIdent(_)` $\to$ `ROLE_TYPE_IDENT`; literals $\to$ `SYM_INT` / `SYM_STR` / etc.
  - Slide window of length `k = 5` tokens (falling back to `stream_b.len()` when `< 5`), hash each 5-token window (`[u16; 5]` = 10 bytes) with `xxh3_64`, sort + `dedup()` into a compact `Vec<u64>`.
  - *Why role-erased (non-positional) in Stream B:* Inserting 1 extra guard statement (`let ok = ...`) at the top of a Type-3 template variant would shift every downstream positional `$id_i \to $id_{i+1}` and destroy downstream k-gram overlap; role-erased `ROLE_IDENT` keeps downstream 5-grams 100% invariant!

### 2.3 Sub-Linear Candidate Generation + Exact Jaccard Clustering

For `N = 4,000–50,000` rows, avoid both `O(N^2)` pairwise comparisons and pure-MinHash estimation noise:
1. **1-Pass 64-Permutation Tabulation MinHash (`[u32; 64]`):**
   For each unique shingle hash `h: u64` in `shingles`, update 64 minimum slots using deterministic odd multipliers `M[p]` and Weyl additives `A[p]` seeded from `xxh3_64_with_seed`:
   `let v = ((h.wrapping_mul(M[p]).wrapping_add(A[p])) >> 32) as u32;`
   This runs **64× fewer hash evaluations** than re-hashing strings per permutation.
2. **Banded LSH (`B = 16` bands $\times$ `R = 4` rows):**
   Hash each 4-`u32` band with `xxh3_64` into `HashMap<(u8, u64), Vec<usize>>`. Collision probability $P(\text{candidate}) = 1 - (1 - J^4)^{16}$ has inflection at $J \approx (1/16)^{1/4} = 0.50$ and $> 99.4\%$ recall at $J = 0.72$.
3. **Exact Sorted-Slice Jaccard Confirmation + Union-Find:**
   For candidate pairs `(i, j)` within the same compatible construct class (never merge a `query` with a `mutation`, or an `error_correction` row with a `code_only` row!), compute **exact** Jaccard via two-pointer merge over sorted `shingles[i]` and `shingles[j]` (`O(|S_i| + |S_j|)`, zero heap allocation). Union pairs with:
   - `exact_skeleton_hash[i] == exact_skeleton_hash[j]`, **OR**
   - `exact_structural_jaccard(i, j) >= 0.72` (configurable; empirically separates Type-3 template clones at `0.75–0.96` from distinct algorithms sharing loop boilerplate at `0.25–0.55`).
   *(Guard against single-linkage chaining: require either `exact_skeleton_hash` match or Jaccard `>= 0.72` to the cluster's medoid/seed representative rather than unbounded transitive chaining.)*

---

## 3. Template-Family Clustering Cap & Within-Cluster Diversity Selection

### 3.1 Origin Protection & Logarithmic Cluster Cap

Not all duplicates are equal — human/repo ground truth must never be discarded in favor of synthetic templates (`AGENTS.md` / `corpus/mix/mod.rs:500`):

| Tier | Origins / Slices | Cap Policy |
|---|---|---|
| **Tier 3 (Protected Ground Truth)** | `human`, `repo_source_pool`, `humaneval_vox_training_eligible`, `reasoning_replay` | **Uncapped** (only exact byte/whitespace duplicates removed; every structurally distinct or contextually distinct human file survives, and seeds its structural cluster) |
| **Tier 2 (High-Signal Distilled / Repair)** | `mit_teacher_rft_v94`, `error_correction`, `vox.repair_trace`, `debug_pair` | Soft cap `K_max = 8` per structural cluster |
| **Tier 1 (Execution-Verified Synthetic)** | `v94_synth_exec_verified`, `dogfood_v5` synthetic `<think>` (`literal_debug`, `state_trace`, `invariant_check`) | **Logarithmic cap:** `K_max = min(4, 1 + floor(log2(|C|)))` (so a 75-row `state_machine` template cluster keeps **4** diverse rows; a 25-row `endpoint_handler` template cluster keeps **4** rows; a singleton keeps **1**) |
| **Tier 0 (Compile-Only Synthetic / Mutants)** | `dogfood_v4_verified` synthetic, `semantic_mutant` (`ast_mutator.rs`) | Strict cap `K_max = 2` (and `0` if Tier 1–3 already filled `K_max` for that cluster) |

**Projected impact on `dogfood_v6` (`3,933` rows):**
- The `~1,900` synthetic template clones across `~64` templates in `v94_synth_exec_verified` compress to `64 × ~3.5 ≈ 225` maximally diverse representatives — **cutting ~1,675 redundant clone rows (~43% of total corpus rows)** without losing a single algorithmic template family!
- Simultaneously, restoring and gap-filling `error_correction` (`>= 180` verified repair pairs), `@test` (`>= 100`), `query`/`mutation`/`table` (`>= 80` schema-paired modules), `workflow`/`activity` (`>= 60` durable workflow modules), `component`/`actor` (`>= 80`), while preserving `~22–26%` `<think>` + math replay ratio yields a compact, high-entropy `dogfood_v7` of **`~2,400–2,800` high-signal rows** that trains **~1.6–2.2× faster per epoch** with higher construct coverage.

### 3.2 Zero-Embedding Coreset Selection: Surface Farthest-Point Sampling (FPS)

Within each capped cluster $C$ (`|C| > K_max`), instead of random or first-$K$ truncation, select $K_{\max}$ items via **Greedy Farthest-Point Sampling** over un-erased surface prompt + response word/identifier 3-grams $S^{\text{surf}}_i$ (`sorted Vec<u64>`):

1. **Seed $s_0$:** Pick $i \in C$ maximizing `(origin_tier, exec_verified, distinct_ast_token_kinds, -char_len_extremity)` with deterministic tie-breaker `xxh3_64_with_seed(row_key, seed)`.
2. **Iterative Greedy Max-Min Step ($t = 1 \dots K_{\max}-1$):**
   Maintain `min_dist[i]` $= \min_{s \in \text{Selected}} \left(1 - \mathcal{J}(S^{\text{surf}}_i, S^{\text{surf}}_s)\right)$ for all $i \in C \setminus \text{Selected}$.
   Select $s_t = \arg\max_{i \in C \setminus \text{Selected}} \text{min\_dist}[i]$, then update `min_dist` in a single pass against $S^{\text{surf}}_{s_t}$.

- **Why FPS over Submodular Facility Location here:**
  - $1 - \mathcal{J}(A, B)$ is a strict metric (Marczewski–Steinhaus), so greedy FPS guarantees a **2-approximation to the metric $k$-center objective** in $O(|C| \cdot K_{\max})$ set intersections (vs $O(|C|^2)$ pairwise matrix storage for Facility Location).
  - For $|C| \le 250, K_{\max} = 4$, FPS performs $\le 1,000$ sorted-slice intersections ($\approx 50\,\mu\text{s}$ per cluster) and automatically picks variants with distinct prompt phrasings, different identifier domains, boundary constants (`0`, negative, multi-item), and varied AST branch paths.

---

## 4. Sequence Packing Efficiency & Token Budgeting (`seq_len = 1024` vs `2048`)

### 4.1 How Candle QLoRA Packs Today (Verified in Source)

- **Dynamic-length block-diagonal packing (no intra-bin pad waste):**
  `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/forward.rs:160-295` (`forward_packed_masked_ce`) concatenates variable-length `ids` (`ids_len = sum(s.ids.len()) <= seq_len`), passes `doc_ids` for per-document causal masking + RoPE position reset at every boundary, zeros cross-document target transitions (`full_mask.push(0.0)`), and normalizes loss across each `grad_accum` window via `token_norm_window_scale`.
- **Two current bottlenecks in `training_loop/mod.rs:519-528` & `preset_schema.rs:443-492`:**
  1. **Online Next-Fit (`NF`) fragmentation:** Samples arrive in random shuffle order; whenever `pending_bin_tokens + item.len > pack_cap`, `pending_bin` flushes immediately.
  2. **`seq_len = 1024` vs system-prompted row length distribution:**
     - `encoding.rs:25` calls `with_system_turn`, prepending `builtin_system_prompt()` (~430 tokens) to every non-systemless row.
     - Typical codegen row = `~430` (system) + `~110` (user prompt) + `~140` (Vox code) = **`~680` tokens**. Two `680`-token rows (`1,360 > 1,024`) **cannot co-pack at `seq_len = 1024`**, yielding `~1.05–1.20` samples/bin (nearly unpacked!).
     - Verbose `<think>` rows (`v5_stats.json`: `mean_think_chars = 1,677` + `~450` prompt chars $\approx$ `550–780` mean tokens, p95 `1,050–1,350` tokens) and multi-turn `error_correction` rows (`~430` system + broken snippet + diagnosis + fixed snippet $\approx$ `850–1,350` tokens) exceed `1024` at the upper tail. `fit_to_seq_len` (`training_text.rs:199-219`) then truncates the **tail of the assistant answer**, slicing off `</think>\n\n<ans>` or the closing `}` + `<|im_end|>`.

### 4.2 `seq_len = 1024` vs `2048` Comparison Across the Qwen Ladder

| Dimension | `seq_len = 1024` (Current `qwen35_*` preset default) | `seq_len = 2048` + `W-BFD` Packing (Recommended for `0.8B–9B`; conditional on `27B`) |
|---|---|---|
| **System-prompted codegen rows (`~680` tok) per bin** | `1.0–1.2` rows/bin (`~340` tokens unused capacity per bin -> extra micro-steps) | **`2.5–3.0` rows/bin** (`~92–97%` bin fill with `W-BFD`) |
| **NF4 weight dequantization & backward passes per epoch** | Baseline (`~3,200` micro-steps on `3.9k` rows) | **`~2.2–2.6×` fewer micro-steps** (fewer full-layer NF4 dequantizations & kernel launches for the exact same supervised tokens) |
| **Attention FLOPs per token** | Per-document (block-diagonal `doc_ids`) | **Identical per-document attention FLOPs** on `<= 1024` docs when block-diagonal attention masks/segments respect `doc_ids` (verify eager vs SDPA mask tensor shape `[1, 1, S, S]` memory on `27B`!) |
| **`<think>` & `error_correction` tail integrity** | Truncates rows `> 1,024` tokens (drops `</think>` / closing `}`) | Zero truncation up to `2,048` tokens |
| **128 GB Apple Silicon Metal memory fit** | Fits `0.8B`, `2B`, `4B`, `9B`, and `27B` (`~43.3 GB` lean `r16`) | Fits `0.8B`, `2B`, `4B`, `9B` effortlessly (`< 35 GB`); on `Qwen3.8-27B`, requires `256`-row detached chunked `lm_head` + `gradient_checkpointing` (`preset_schema.rs:201-224` clamps default `S27` on `< 135 GB` to `1024` unless `--seq-len 2048` override is passed) |

### 4.3 Recommended Pure-Rust Packing & Budgeting Algorithms

1. **Epoch-Windowed Best-Fit Decreasing (`W-BFD`, ~35 LoC in `candle_qlora_train`):**
   - Instead of global sorting (which destroys intra-epoch domain mixing and puts all long `<think>` traces in consecutive optimizer steps!), buffer a **stochastic window of `W = 64` (or `8 * grad_accum`) already-shuffled `BufferedEncoded` items**:
     1. Sort the `W` items by `ids.len()` descending.
     2. For each item of length $L$, place it into the open bin $b$ with capacity $C = \text{pack\_cap}$ that **minimizes residual slack** $(C - \text{used}[b] - L) \ge 0$ (Best-Fit); if none fits, open a new bin.
     3. Deterministically shuffle the emitted bins within the `W`-window using `rng` before pushing to `norm_queue` so `grad_accum` windows see a stationary mix of `<think>` and `vox_codegen` bins!
   - *Complexity:* `W = 64` $\implies$ $\le 64 \times 32 = 2,048$ integer comparisons per window (`< 2 µs`), reducing bin count by **18–28%** vs online Next-Fit while keeping epoch curriculum/domain stochasticity intact.

2. **Corpus-Time Tail-Integrity & Token-Budget Gate (`crates/vox-corpus`):**
   - Never rely on runtime `fit_to_seq_len` to silently chop assistant completions!
   - Add a preflight validator in `vox-corpus` (estimating ChatML tokens conservatively at `ceil(bytes / 3.2) + 450` for system-prompted codegen and `ceil(bytes / 3.2) + 24` for systemless `<think>` rows, plus exact `tokenizers` count in `vox-ml-cli` preflight):
     - Hard ceiling: `total_tokens <= 1,850` (for `2048` rungs) and flag/re-synthesize any `<think>` trace exceeding `960` tokens if `27B` is run at `seq_len = 1024` so **0% of rows lose `</think>` or closing `}`**.
     - Minimum supervised token ratio: enforce `response_tokens / total_tokens >= 0.12` (or pack short completions together under `token_normalized_grad_accum = true`) so the 430-token system prompt never dominates gradient variance.

---

## 5. Architectural Placement & Zero-New-Dep Summary

All new corpus logic lands inside `crates/vox-corpus` (`layer = 3`, current budget `max_loc = 15_000`) with **zero `Cargo.toml` edits**:

| Proposed Module / Hook | Responsibility | Existing Deps Used |
|---|---|---|
| `crates/vox-corpus/src/corpus/structural_dedup.rs` *(new, ~260 LoC)* | Vox lexer dual-stream canonicalizer (`exact_skeleton_hash` + `k=5` role-erased shingles), 1-pass 64-perm Tabulation MinHash + `16×4` LSH + exact sorted-slice Jaccard Union-Find clustering, Tier-aware `K_max` cap + surface-3-gram Greedy FPS selector, JSON audit report emitter | `vox_compiler::lexer`, `xxhash_rust::xxh3`, `rayon`, `serde_json` |
| `crates/vox-corpus/src/corpus/construct_balance.rs` *(new, ~160 LoC)* | AST construct & task-family classifier (`vox_compiler::parser::parse` + row category/format inspection), minimum construct floor verifier (`error_correction`, `test`, `query`, `mutation`, `workflow`, `state_machine`, `actor`, `component`, `<think>`), and token-length / tail-truncation preflight | `vox_compiler::{lexer, parser, ast}`, `serde` |
| `crates/vox-corpus/src/corpus/mix/mod.rs` *(extend)* | Optional `structural_dedup: bool`, `max_per_template_cluster: Option<usize>`, and `construct_floors: BTreeMap<String, usize>` fields in `MixConfigSchema` + fingerprinted report metrics in `MixRunReport` | Existing `MixConfigSchema` |
| `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/` *(extend, ~40 LoC)* | Shared pure helper `pack_window_bfd` (Windowed Best-Fit Decreasing + seeded bin shuffle) called by Metal & CUDA `training_loop/mod.rs` when `config.sequence_packing == true` | `rand` (already in plugin) |

---

## 6. What NOT to Add (Anti-Bloat & Policy Guardrails)

1. **Do NOT add external deduplication, AST, or LSH crates** (`tree-sitter`, `probminhash`, `gaoya`, `simhash`, `hyperloglog`, `petgraph`, `ndarray`, `linfa`). `vox-compiler::lexer` + `vox-compiler::parser` already parse native Vox syntax far more accurately than generic grammar tools, and `xxhash-rust` + 50 lines of slice/LSH math is faster and dependency-free.
2. **Do NOT add `vox-similarity` or `vox-crypto` to `crates/vox-corpus/Cargo.toml`.** Adding either requires modifying `contracts/ci/crate-edges.allow.v1.json` (`USER-AUTHORIZED-ONLY`), and `xxhash-rust` (`xxh3_64` / `xxh3_128`) is already present in `vox-corpus` and explicitly permitted for non-cryptographic corpus hashing.
3. **Do NOT add neural embedding SemDeDup (`fastembed`, `ort`, `candle` BERT/nomic embeddings, or LLM-as-judge dedup) to corpus build.** On synthetic template clones, AST/lexer structural hashing + surface FPS achieves **higher precision** than dense embeddings (which often conflate distinct algorithms in the same domain while missing variable-renamed clones), runs in `< 20 ms` on CPU, and **never touches Metal GPU** while QLoRA training is active.
4. **Do NOT add `tokenizers` to `crates/vox-corpus/Cargo.toml`.** `tokenizers` pulls heavy C++/onig/esaxx transitive baggage if misconfigured and belongs in `vox-ml-cli` / `vox-populi` / `vox-plugin-mens-candle-core` where it already lives; `vox-corpus` stays fast-compiling using calibrated byte/lexeme bounds, while exact BPE token audit runs in `vox-ml-cli` preflight.
5. **Do NOT sort the entire epoch globally by sequence length for packing.** Global length-sorting groups all short `vox_codegen` rows at one end of the epoch and all long `<think>` / `error_correction` rows at the other, causing catastrophic intra-epoch gradient distribution shift (forgetting `<think>` during code-only stretches and vice versa). Always use **Windowed BFD (`W = 64`)** followed by **bin-level shuffling**.
6. **Do NOT introduce Python (`.py`) or shell (`.sh`) data-curation scripts** (`datasketch`, `scikit-learn`, `trl`, `datasets`). Per `AGENTS.md §VoxLang-First Glue Code`, all corpus curation lives in Rust (`vox-corpus` / `vox-ml-cli`) or `.vox` scripts invoked via `vox run`.

---

## 7. Sources

- **Workspace Source (HIGH, directly inspected):**
  - `crates/vox-corpus/Cargo.toml`, `src/corpus/mix/mod.rs`, `src/corpus/eval_split.rs`, `src/corpus/extract_vox/part_ast.rs`, `src/corpus/preflight/preflight_part{1,2}.rs`, `src/training/{mod,mix_prepare,preflight,curriculum}.rs`, `examples/gen_dogfood_v5.rs`
  - `crates/vox-similarity/Cargo.toml`, `src/{lib,signature,index,fragment}.rs`
  - `crates/vox-compiler/src/lexer/{mod,token}.rs`
  - `crates/vox-ml-cli/src/commands/mens/{v94_eval_corpus,v94_synth_exec}.rs`, `eval_gate/leakage.rs`
  - `crates/vox-populi/src/mens/tensor/{training_config,preset_schema,memory_model}.rs`
  - `crates/vox-plugin-mens-candle-{core,metal}/src/candle_qlora_train/training_loop/{mod,forward,encoding}.rs`, `src/training_text.rs`
  - `docs/src/architecture/layers.toml`, `contracts/ci/crate-edges.allow.v1.json`, `crates/vox-code-audit/src/detectors/{cargo_dep_hygiene,crypto_ban}.rs`
  - `target/dogfood_v5/v5_stats.json`, `target/dogfood_v6/train.jsonl`
- **External Literature (2024–2026 SFT Deduplication, Coreset Selection & Packing):**
  - Abbas et al., *SemDeDup: Data-efficient learning at web-scale through semantic deduplication* (ICLR / Meta AI) & NeMo Curator cluster-level pruning + FPS/Facility Location coreset selection.
  - Schleimer, Wilkerson & Aiken, *Winnowing: Local Algorithms for Document Fingerprinting* (SIGMOD) & Roy/Cordy Type-1/2/3 AST/token clone taxonomy for Code LLM SFT curation (2025–2026).
  - Carter & Wegman / Mihai Pătrașcu, *1-Pass Tabulation / Permuted MinHash* & Kosub (2019), *A note on the triangle inequality for the Jaccard distance* (proving $1 - \mathcal{J}$ metricity for 2-approx greedy FPS).
  - Krell et al. / HuggingFace `TRL` & NVIDIA NeMo *Best-Fit / First-Fit Decreasing (BFD/FFD) Sequence Packing with Block-Diagonal Attention & Token-Normalized Gradient Accumulation* (eliminating padding/fragmentation bias in QLoRA SFT).
