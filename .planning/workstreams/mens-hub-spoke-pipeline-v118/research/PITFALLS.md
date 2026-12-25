# Pitfalls Research: Mens Hub-Spoke Pipeline (`v11.8`)

**Workstream:** `mens-hub-spoke-pipeline-v118` (GSD Milestone `v11.8`)  
**Scope:** Multi-spoke QLoRA/MLX/Candle training, 4-layer corpus decontamination, statistically powered evaluation, KV-cache-safe tool routing, quantization & serving safety, repo lint guards, and adapter supply-chain security.

---

## Summary Matrix

| # | Pitfall | Failure Mode | Mandatory Prevention Rule |
|---|---|---|---|
| 1 | `--use-rslora` $5.66\times$ Hidden LR Multiplier | Gradient blowup at `1e-4` or under-adaptation at `alpha=8` | Standard $\alpha/r = 2.0$ for $r \le 32$, `effective_batch_seqs <= 16`, `effective_lora_lr` preflight |
| 2 | Legacy JSX/React & Route Contamination in `RECIPE.md` | Stale syntax (`import react.use_state`, `raw_class=`), `/recipes` overlap, `scroll_region` starvation (`7/8` failures) | Purge legacy JSX/React pools, remove `v11_cov_route_recipes` overlap, rebalance `scroll_region` |
| 3 | Lexical-Only Decontamination Mirage (`arXiv:2602.12413`) | 5/8-gram catches $\le 10.87\%$; `5%` soft contamination fakes `+26.4 pp` with zero OOD transfer | 4-layer pipeline: n-gram + AST Type-2 + `Qwen3-Embedding-0.6B` ($\tau \ge 0.80$) + judge + cross-bench control |
| 4 | Under-Powered Suites & Unsealed Retries (`v11.7` audit) | `n = 24` gives `28%` power at `+20 pp`; 11+ retries on 80 items creates `~24%` false-pass risk | Expand primary suites to `n >= 105` (`80%` power at `+12 pp`) + sealed confirmation split |
| 5 | Naive Dynamic Tool Shortlisting Busting KV Cache | Mutating index-0 tool schemas per turn destroys prompt-prefix KV cache (`v2.9–v3.2`) | Immutable spoke-pinned core tools (`<=6`) + append-only session-monotonic semantic shortlist (`<=4`) |
| 6 | NF4-Trained LoRA on BF16 Base & `mxfp4` / `Q3_K_M` Collapse | `-33 pp` EM (`trl#7231`), `mxfp4` MLX failure, OOS abstention collapse (`83% -> 40%` / `39% -> 0%`) | Block unmerged NF4 adapters on BF16, block `mxfp4` fusion, hard-ban `Q3_*`/`Q2_*`; keep Candle NF4+LoRA separate (`28/28` exact) |
| 7 | Standard LoRA Base-KV Sharing Loss (`arXiv:2609.17109`) | `-4.6` EM / `-4.5` F1 degradation and copied KV cache (`12%` saving) | Require true aLoRA ($t_{\text{invoke}}$) on `vLLM v0.35.0` |
| 8 | Constrained Decoding & `<think>` Corruption | Masking `<think>` breaks reasoning; `verified` before `reasoning` drops `50% -> 35%`; missing `": "` drops `-21 pp` | Never mask `<think>`; emit `reasoning` before `verified`; preserve exact JSON `": "` spacing |
| 9 | `hub-cards.yaml` `has_stray_digit` & Retired Crate Lint Traps | Stray ASCII digits outside ladder sizes fail config parse; bare `` `vox-lang` `` in `docs/src/` fails drift check | No digits outside ladder sizes in `purpose`/`why`; write `` `spoke:vox-lang` `` in `docs/src/` |
| 10 | Adapter Supply-Chain Backdoors & Serving CVEs | 35 MB LoRAs hide exfil triggers; `vLLM < 0.35.0`, yanked `mlx-lm 0.31.0`, old `llama.cpp` expose RCE/DoS | Meta Rule-of-2, `BLAKE3` `tools/list` pin, `--offline` loopback lock, CVE floors, trigger scans |

---

## 1. `--use-rslora` $5.66\times$ Hidden LR Multiplier (`v11.5` vs. Schulman et al.)

- **What goes wrong:** Enabling `--use-rslora` changes LoRA adapter scaling from $\alpha / r$ to $\alpha / \sqrt{r}$. At $r = 32, \alpha = 64$, `rslora` sets the multiplier to $64 / \sqrt{32} = 11.31$ instead of standard $64 / 32 = 2.0$ — a hidden $5.66\times$ effective step amplification. Pairing `rslora` with Schulman et al.'s recommended `10x` FullFT LoRA learning rate (`1e-4`) pushes effective updates into gradient blowup, while dropping to `alpha = 8` (as seen in `v9.9` 27B runs) under-adapts capacity.
- **Why it happens:** Training configs specify `lora_alpha`, `lora_rank`, `lr`, and `use_rslora` independently without computing the combined effective update magnitude (`effective_lora_alpha` in `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/finalize.rs:42` diverges from standard $\alpha / r$).
- **Prevention rule:**
  1. Disable `--use-rslora` for $r \le 32$ and enforce standard scaling $\alpha / r = 2.0$ (e.g., $r = 32, \alpha = 64$).
  2. Cap `effective_batch_seqs <= 16`.
  3. Require an automated `effective_lora_lr` preflight check before GPU allocation that computes `lr * scale_factor` against the Schulman et al. `10x` FullFT ceiling and aborts on blowup or under-scaling regimes.
- **Warning signs:** Early loss spikes or NaN gradients when `use_rslora: true` is paired with `lr >= 1e-4`; stagnant validation loss when `alpha = 8` is used on 27B runs.

---

## 2. Legacy JSX/React & Route Contamination in `RECIPE.md`

- **What goes wrong:** `mens/data/train/v11_vox_lang/RECIPE.md` concatenates and `awk`/`shuf`-samples `mens/data/verified_vox_codegen_v2.jsonl`, which injects legacy JSX/React patterns (`import react.use_state`, `raw_class=`) into active `vox-lang` training mixes. Additionally, `cov.jsonl`, `bento.jsonl`, and `fw.jsonl` all retain `v11_cov_route_recipes`, whose `/recipes` route overlaps directly with a `vuv_v2_heldout` eval item, while `scroll_region` is starved in the mix (producing `7/8` failures on `vuv_shells` in `v11-vox-lang-4b-fw-r2`).
- **Why it happens:** `RECIPE.md` relies on ad-hoc shell mixing (`cat ... | shuf42 | head -454` with `srand(42)`) across legacy pools without schema/AST filtering, held-out domain exclusion, or per-construct coverage quotas.
- **Prevention rule:**
  1. Retire `RECIPE.md` shell `awk`/`shuf` recipes; build mixes solely through typed `.vox` / `vox corpus mix` pipelines that reject legacy constructs (`import react.*`, `raw_class=`) via compiler/AST checks.
  2. Strip `v11_cov_route_recipes` and any `/recipes`-domain rows from all training splits prior to packaging.
  3. Enforce minimum per-construct coverage quotas (specifically including `scroll_region` in `vuv_shells`) gated before training launch.
- **Warning signs:** Training JSONL contains `raw_class=` or `import react.use_state`; `vuv_shells` fails on `undefined scroll_region`; held-out eval prompts match route paths present in `cov444_ids.txt`.

---

## 3. Lexical-Only Decontamination Mirage (`arXiv:2602.12413`)

- **What goes wrong:** Relying on 5-gram or 8-gram string overlap catches at most `<= 10.87%` of semantic duplicates. Per `arXiv:2602.12413`, even `5%` soft (paraphrased/semantic) contamination inflates benchmark split scores by `+26.4 pp` while delivering zero out-of-distribution (OOD) transfer.
- **Why it happens:** Surface n-gram checks (`eval-gate/leakage.rs`) miss renamed identifiers, reformatted ASTs, and semantically equivalent prompt/solution pairs written in different phrasing.
- **Prevention rule:** Enforce a **4-layer decontamination pipeline** plus a control benchmark before certifying any dataset or eval receipt:
  1. **Layer 1 (Lexical):** Exact & 5-gram/8-gram overlap scan.
  2. **Layer 2 (Structural):** AST Type-2 normalization (alpha-renamed identifiers/literals) fingerprint matching.
  3. **Layer 3 (Semantic):** Dense embedding similarity using `Qwen3-Embedding-0.6B` with cosine threshold $\tau \ge 0.80$.
  4. **Layer 4 (Adjudication):** LLM/human borderline judge on pairs near $\tau$ + a **cross-bench OOD control suite** to confirm real transfer rather than memorization.
- **Warning signs:** High pass-rate jumps on primary splits with flat or regressing scores on external/OOD control benchmarks; n-gram leakage reports `0%` while prompt stems mirror training rows.

---

## 4. Under-Powered Suites & Unsealed Retries (`v11.7` Audit)

- **What goes wrong:** Small evaluation suites such as `vuv_v2_heldout` (`n = 24`) have only `28%` statistical power to detect a `+20 pp` improvement (consistent with `crates/vox-eval/src/corpus_stats.rs`). Iterating with `11+` retries against a single 80-item suite induces a `~24%` spurious-pass probability via multiple comparisons (`1 - (1 - \alpha)^k` noise hunting).
- **Why it happens:** Suites were sized for quick local runs (`n = 20–36`), and teams re-evaluate successive checkpoints or prompt tweaks against the same visible eval split without sealing a confirmation set.
- **Prevention rule:**
  1. Expand every primary gating suite to **`n >= 105`** (achieving `>= 80%` power at `+12 pp` effect size).
  2. Maintain a **sealed confirmation split** (`training_eligible: false`, never inspected during checkpoint selection or retry loops) used strictly for final promotion.
  3. Track retry attempts in an append-only attempt ledger and apply Holm/family-wise correction across suites.
- **Warning signs:** Gate decisions resting on `n < 100` suites; >2 checkpoint evaluations against the same unsealed split without power/FDR adjustment; McNemar $p$-values ignored or disabled.

---

## 5. Naive Dynamic Tool Shortlisting Busting KV Cache

- **What goes wrong:** Rewriting or reordering tool definitions at index `0` of the prompt on every turn (naive dynamic tool shortlisting) invalidates the entire prefix KV cache (`v2.9–v3.2`), causing latency spikes and redundant prefill compute on local and pooled inference engines.
- **Why it happens:** Injecting per-turn RAG-selected tool schemas ahead of conversation history or mutating the initial system/tools block shifts token offsets for all subsequent turns.
- **Prevention rule:**
  1. Pin an **immutable spoke-pinned core tool block (`<= 6` tools)** at the fixed prefix position across the full session.
  2. Place retrieved/specialized tools (`<= 4` tools) in an **append-only, session-monotonic semantic shortlist** appended *after* the immutable prefix so previously cached key-value states remain valid across turns.
- **Warning signs:** Prefix cache hit rate dropping near `0%` on multi-turn tool calls; `tools` array changing length or ordering at index `0` between turns `t` and `t + 1`.

---

## 6. NF4-Trained LoRA on BF16 Base (`trl#7231`, `-33 pp` EM) & `mxfp4` / `Q3_K_M` Collapse

- **What goes wrong:**
  - Applying an unmerged QLoRA adapter trained against an **NF4-quantized base** directly onto a **BF16 base** causes severe distribution mismatch (`trl#7231`: **`-33 pp` Exact Match**).
  - Running MLX LoRA fusion against **`mxfp4`** quantized bases fails/corrupts weights.
  - Aggressive GGUF quantization (**`Q3_K_M` / `Q3_*` / `Q2_*`**) collapses out-of-scope (OOS) abstention (`83% -> 40%` and `39% -> 0%`).
- **Why it happens:** QLoRA adapters learn compensatory weights conditioned on the quantization noise of the specific base precision (e.g., NF4 codebook error); swapping to BF16 or incompatible sub-4-bit formats breaks calibrated decision boundaries, especially calibration-sensitive abstention logits.
- **Prevention rule:**
  1. **Hard-block** loading unmerged NF4-trained adapters onto BF16 bases (require dequantized-merge or matching-precision training/export).
  2. **Hard-block** `mxfp4` MLX adapter fusion.
  3. **Hard-ban** `Q3_*` and `Q2_*` quantizations in serving and eval gates (`Q4_K_M` / `Q6_K` / `Q8_0` minimum depending on calibration gate).
  4. Keep **native Candle NF4+LoRA** on its verified isolated path (`28/28` exact parity verified) rather than mixing adapter artifacts across Candle/MLX/BF16 backends without precision provenance checks.
- **Warning signs:** Adapter metadata missing `base_quantization` provenance; sudden drop in OOS abstention rate after GGUF export; EM collapse (`> 20 pp`) when serving a QLoRA adapter on a BF16 engine.

---

## 7. Standard LoRA Base-KV Sharing Loss (`arXiv:2609.17109`)

- **What goes wrong:** Sharing unmodified base-model KV cache tensors across requests that run standard LoRA adapters degrades accuracy by **`-4.6` EM / `-4.5` F1** (`arXiv:2609.17109`), while still forcing KV memory copying that yields only **`12%`** memory savings.
- **Why it happens:** Standard LoRA modifies `K` and `V` projections throughout the entire context prefix; reusing pre-adapter base KV states creates a representation mismatch between historical tokens and adapter-transformed query states.
- **Prevention rule:**
  1. Prohibit base-KV sharing with standard full-sequence LoRA adapters.
  2. Require **true activated LoRA (aLoRA)** applied strictly from invocation offset $t_{\text{invoke}}$ onward, served on **`vLLM >= v0.35.0`**.
- **Warning signs:** Serving config enabling shared prefix KV caching alongside multi-tenant standard LoRA without $t_{\text{invoke}}$ isolation; subtle `-4` to `-5` point EM/F1 regressions under batched multi-adapter serving vs. single-adapter runs.

---

## 8. Constrained Decoding & `<think>` Corruption

- **What goes wrong:**
  - Applying JSON/grammar constraints that mask out `<think>` tokens breaks reasoning-model chain-of-thought generation.
  - Ordering `verified` fields *before* `reasoning` in constrained schemas drops accuracy from **`50% -> 35%`**.
  - Omitting the trailing space in JSON key delimiters (`":"` instead of `": "`) under constrained grammars drops accuracy by **`-21 pp`** due to BPE tokenization misalignment.
- **Why it happens:** Structured-output FSMs/regexes force premature commitment before reasoning tokens are emitted and split standard multi-character JSON tokens (`": "` is a single token in Qwen/Llama tokenizers) into unnatural sub-token sequences.
- **Prevention rule:**
  1. **Never mask `<think>`** (or closing `</think>`) in constrained decoding grammars for reasoning models; attach grammar constraints *after* `</think>`.
  2. Always place **`reasoning` before `verified`** (or verdict fields) in structured schemas.
  3. Preserve canonical tokenizer spacing (`": "` after keys) in all JSON grammar templates and validate tokenization against the target model's BPE vocab.
- **Warning signs:** High schema-compliance rate paired with `-15` to `-25 pp` accuracy collapse; truncated or empty `<think>` blocks; grammar regex lacking whitespace after colons.

---

## 9. `hub-cards.yaml` `has_stray_digit` & Retired Crate Lint Traps

- **What goes wrong:**
  - `crates/vox-populi/src/mens/hub_card/config.rs:94` (`has_stray_digit`) rejects **any** ASCII digit (`0–9`) outside explicit ladder size tokens (`SIZES`, e.g. `4B`, `27B`, `0.6B`) inside `spokes[*].purpose` and `sizes[*].why`. Any stray version number, count, or GB figure breaks hub-card validation.
  - `vox audit docs --check-drift` (`crates/vox-doc-pipeline/src/claims/resolver.rs:172`) flags bare `` `vox-lang` `` in `docs/src/` as a retired crate reference.
- **Why it happens:** `has_stray_digit` enforces that numeric metrics come from verified run records rather than hand-authored prose; `vox-lang` was retired as a crate name while remaining an active spoke identifier.
- **Prevention rule:**
  1. Write `hub-cards.yaml` `purpose` and `why` fields with zero digits outside exact `SIZES` tokens (spell out numbers or omit metrics; let record hydration supply numbers), and run `cargo test -p vox-populi hub_card` after edits.
  2. In `docs/src/`, always write `` `spoke:vox-lang` `` (never bare `` `vox-lang` ``) and verify with `vox audit docs --check-drift`.
- **Warning signs:** CI failures on `hub-cards.yaml: spokes ... purpose holds a digit` or `sizes.*.why holds a digit`; `vox audit docs --check-drift` flagging `` `vox-lang` `` in newly authored documentation.

---

## 10. Adapter Supply-Chain Backdoors & Serving CVEs

- **What goes wrong:**
  - **LoRA Backdoors (CSA Nov 2026):** Malicious `~35 MB` LoRA adapters can embed dormant triggers that exfiltrate secrets or execute unintended tool calls when activated, bypassing static code scans.
  - **Serving CVEs:** Unpatched **`vLLM < 0.35.0`** (`CVE-2026-114053`, `CVE-2026-151508`), yanked **`mlx-lm 0.31.0`**, and outdated **`llama.cpp`** builds expose RCE and DoS vectors when loading untrusted adapters, templates, or remote weights.
- **Why it happens:** Treating `.safetensors` / GGUF adapters and local inference servers as trusted internal artifacts without provenance pinning, network isolation, or minimum engine version floors.
- **Prevention rule:**
  1. Enforce **Meta Rule-of-2** on agent/adapter tool execution (no single session combines untrusted inputs, sensitive local state/secrets, and external communication/exfil).
  2. Pin MCP/tool manifests via **`BLAKE3` `tools/list` hashes** to detect runtime tool-schema tampering.
  3. Lock serving runtimes with **`--offline`** and **loopback-only** bind addresses (`127.0.0.1`).
  4. Enforce **CVE version floors** in preflight (`vLLM >= 0.35.0`, block yanked `mlx-lm == 0.31.0`, pin patched `llama.cpp` floor).
  5. Run **backdoor trigger scans** and weight/canary behavioral probes on every externally sourced or newly trained adapter prior to registry promotion.
- **Warning signs:** Serving daemon listening on `0.0.0.0` or fetching HF revisions dynamically without `--offline`; `vLLM < 0.35.0` or `mlx-lm 0.31.0` in lockfiles/environments; unhashed `tools/list` responses; un-scanned third-party `.safetensors` adapters.
