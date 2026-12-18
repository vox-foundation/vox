---
title: "MENS Hub-and-Spoke, 4-Tier Triage & Zero-Regret Post-Training Architecture SSOT (v11.8)"
description: "Decoupled control/data-plane hub-and-spoke topology, 4-tier execution triage, 4-layer semantic decontamination, 0.8B canary-first post-training, and 6-hub precision-matched serving contract."
category: "Architecture SSOTs"
status: "current"
topic: "mens-training"
domain: "ml"
authorship: "llm-assisted"
authorship_model: "google-deepmind-agent"
---

# MENS Hub-and-Spoke, 4-Tier Triage & Zero-Regret Post-Training Architecture SSOT (v11.8)

<!-- kb:summary -->
This architecture specification defines the v11.8 MENS hub-and-spoke topology, 4-tier execution triage, and zero-regret post-training pipeline. It decouples the orchestrator control plane from worker data planes under single-hop subagent caps, routes inference across deterministic compiler checks, calibrated Tier-1 shortlisting, local hub-and-spoke weights, and Clavis-gated cloud escalation, enforces the canonical spoke roster against eight forbidden compiler-owned domains, binds six serving hubs to strict CVE and quantization bans, and gates adapter promotion through a six-stage (`G0`–`G5`) canary-first, semantically decontaminated pipeline.
<!-- /kb:summary -->

## 1. Decoupled Control Plane vs. Data Plane Topology

MENS v11.8 separates **control-plane routing and policy verification** (pure Rust, deterministic, zero-egress by default) from **data-plane execution and tensor inference** (workers, MCP tools, local serving hubs, and gated cloud endpoints).

```text
+-------------------------------------------------------------------------+
| CONTROL PLANE (vox-orchestrator / vox-compiler / vox-secrets)           |
|  - DispatchRouter: max_chain_depth = 1, <= 7 workers, .vox -> Inline    |
|  - Meta Rule-of-2 guard + BLAKE3 tools/list manifest pinning            |
|  - --offline privacy ledger + Tier 0..3 escalation policy               |
+------------------------------------+------------------------------------+
                                     |
         calibrated dispatch         v         verified receipts / hints
+------------------------------------+------------------------------------+
| DATA PLANE (4-Tier Execution + 6 Serving Hubs + PopuliMesh)             |
|  - Tier 0: voxc / RTK (< 25 ms pruning) / .vox/cache/tee/ / 31/31 HIR   |
|  - Tier 1: Qwen3-Embedding-0.6B + GLiNER2.5-Decide + SchemaShield-Lite  |
|  - Tier 2: Qwen3.5/3.8 hub + active spokes + LFM3-1.7B + Apple SLM      |
|  - Tier 3: Clavis + .voxignore cloud architect (vox_actor_runtime::llm) |
+-------------------------------------------------------------------------+
```

### 1.1 Subagent Dispatch & Single-Hop Invariants

Subagent routing lives in [`crates/vox-orchestrator/src/subagent_dispatch.rs`](../../../crates/vox-orchestrator/src/subagent_dispatch.rs) (`DispatchRouter::route`, `DispatchConfig`, `DispatchSignal`, `DispatchDecision::{Spawn, Inline, Reject}`):

- **Single-Hop Chain Cap (`max_chain_depth = 1`):** v11.8 contracts narrow `DispatchConfig::max_chain_depth` to `1` (the codebase struct default starts at `5` when no contract YAML override is loaded), rejecting recursive worker fan-out at depth `>= 1`.
- **Bounded Concurrency (`<= 7` workers):** Root orchestrator fan-out is capped at `<= 7` concurrent workers to bound unified-memory pressure, lock contention, and verification latency.
- **Single-File `.vox` `Inline` Rule:** Single-file `.vox` edits and repairs resolve directly to `DispatchDecision::Inline` in the parent turn rather than spawning child contexts, avoiding duplicate prefix-KV warmups and parent file-lock inheritance (`parent_lock_held`).

### 1.2 Security Boundaries & Privacy Ledger

- **Meta Rule-of-2 Isolation:** No agent turn or worker session may simultaneously combine (a) untrusted external/user input ingestion, (b) privileged secret or private-repo state access, and (c) unmediated external egress or state-mutating tool execution. Crossing any two triggers deterministic Tier-0/Tier-1 sanitization or blocks dispatch.
- **`BLAKE3` `tools/list` Pinning:** MCP server tool schemas returned by `tools/list` are hashed with `BLAKE3` and pinned per session/catalog snapshot; any unpinned schema mutation mid-session aborts tool invocation before argument binding.
- **`--offline` Privacy Ledger:** Running with `--offline` enforces local-only resolution across `vox-actor-runtime::llm` (`crates/vox-actor-runtime/src/llm/mod.rs`) and records an append-only privacy ledger proving zero Tier-3 outbound requests and zero unpinned network calls.

---

## 2. Four-Tier Execution Triage (`Tier 0` -> `Tier 3`)

Requests descend tiers **only** when the preceding deterministic or lower-cost tier cannot resolve the task cleanly.

| Tier | Substrate & Models | Latency / Cost Contract | Primary Responsibilities & Codebase Anchors |
| --- | --- | --- | --- |
| **Tier 0** | Deterministic Rust, `voxc`, RTK stdout pruner, `.vox/cache/tee/` | `< 25 ms` pruning, `0` tokens | Compiler checks (`crates/vox-compiler`), `31/31` HIR `correction_hint` diagnostics (`crates/vox-compiler/src/hir/validate.rs`), RTK `< 25 ms` terminal stdout pruning with lossless overflow spilled to `.vox/cache/tee/`, and deterministic codegen emitters. |
| **Tier 1** | `Qwen3-Embedding-0.6B`, `GLiNER2.5-Decide`, `SchemaShield-Lite` | Calibrated `ECE < 0.06` | Semantic/span intent routing, KV-safe monotonic MCP tool shortlisting (preserving prefix tool ordering across turns), and strict JSON-schema / parameter boundary enforcement before execution. |
| **Tier 2** | `Qwen3.5` / `Qwen3.8` base hub + canonical spokes, `LFM3-1.7B`, Apple `SystemLanguageModel` | Local GPU / Apple Silicon UMA | Primary `.vox`, workspace Rust, harness, and speech-to-vox generation across local hubs; `LFM3-1.7B` and Apple `SystemLanguageModel` serve ultra-low-latency local edge paths. |
| **Tier 3** | Frontier cloud architect via `vox_actor_runtime::llm` | Gated by Clavis + `.voxignore` | Complex multi-crate architecture, novel failure recovery, and escalation when Tier 0–2 fail and `--offline` is inactive. Credentials resolve strictly via `vox-secrets` Clavis; context filtering obeys `.voxignore`. |

### 2.1 Tier-0 Deterministic & HIR Hint Contract

- **RTK `< 25 ms` Pruning + `.vox/cache/tee/`:** Large test/build stdout streams are deterministically pruned in `< 25 ms` before entering agent context, while the unpruned raw stream is written to `.vox/cache/tee/` so later inspection recovers exact compiler or test lines without re-running commands.
- **`31/31` HIR `correction_hint` Coverage:** All 31 HIR structural validation rules in `vox-compiler` emit structured `correction_hint` payloads (wired across `crates/vox-compiler/src/hir/validate.rs`, `crates/vox-compiler/src/typeck/diagnostics.rs`, and `crates/vox-compiler/src/pipeline.rs`) so Tier-0/Tier-2 repair loops fix syntax and decorator defects in one pass.
- **Measure RTK against the whole bill:** an `80%` cut in shell stdout bytes is a much smaller cut in total prompt tokens once the system prompt, history and output are counted. Report pruning savings as a share of total prompt tokens per session, not of stdout bytes. Native file-read tools bypass the shell hook and are out of RTK scope.
- **Never neural-compress source code:** token-dropping compressors (LLMLingua-2, RECOMP) strip punctuation and bindings and cut code Q&A accuracy. `.vox` and Rust context is reduced only deterministically (HIR/AST signatures, folding). A prose compressor, if ever added, may touch only XML-fenced natural-language prose or session history, and must be deterministic per session so identical prefixes keep identical token IDs (and their KV cache hits).
- **Cache-stable prefix:** the system prompt and tool array are byte-identical across turns and sessions for the same model and profile: no leading timestamps, random UUIDs or tool-order churn.

### 2.2 Tier-1 Calibrated Routing & KV-Safe Shortlisting

- **Calibration Gate (`ECE < 0.06`):** `Qwen3-Embedding-0.6B` and `GLiNER2.5-Decide` confidence scores must maintain Expected Calibration Error `ECE < 0.06` on held-out routing slices before gating Tier-2/Tier-3 escalation.
- **KV-Safe Monotonic MCP Shortlisting:** Tool selection appends or masks shortlisted MCP descriptors monotonically without reordering earlier prefix definitions, preventing prefix KV cache invalidation in `oMLX`, `vLLM`, and `SGLang`.
- **`SchemaShield-Lite`:** Validates emitted tool-call payloads against pinned `BLAKE3` MCP schemas prior to dispatch, rejecting malformed fields deterministically without burning a model round-trip.

---

## 3. Canonical Spoke Roster & Scope Guardrails

Spoke eligibility is machine-enforced by [`contracts/mens/spoke-scope-policy.v1.yaml`](../../../contracts/mens/spoke-scope-policy.v1.yaml), [`crates/vox-corpus/src/training/contract.rs`](../../../crates/vox-corpus/src/training/contract.rs), and `vox ci spoke-policy-guard`.

| Spoke / Component | Status | Scope & Ownership | Gate / Replacement Contract |
| --- | --- | --- | --- |
| `spoke:vox-lang` | `canonical_active` | Proprietary `.vox` syntax, VUV v2 GUI authoring, `@live`/`@cache`/search routes, and `examples/forbidden/` error-to-fix DPO pairs. | `vuv_v2_bench` + `vox_bench` (`McNemar p < 0.05`) |
| `harness` | `canonical_active` | Local agent discipline, `vox_apply_structured_edit`, `context_condense`, prompt-injection defense, and CV repair-directive execution. | `harness_v98_and_cv_repair` (`McNemar p < 0.05`) |
| `vox-arch` | `canonical_active` | First-party Vox workspace Rust (`vox-crypto`, `vox-secrets` Clavis, `vox-db`, `vox-actor-runtime::llm`, `layers.toml`, Tauri 2 commands, Candle-Metal). | `vox_arch_rust_bench` + `rust_bench` (`McNemar p < 0.05`) |
| `oratio` | `canonical_active` | Speech-to-Vox ASR disfluency and spoken-punctuation normalization into canonical `.vox` and CLI intents. | `speech_to_code` (`McNemar p < 0.05`) |
| `ui-interop` | `experimental_gated` | Narrow post-cutoff drift (`Svelte 5/6` runes, `Tauri v2`, `Tailwind v4`, `.mjs` ESM guards, `TSX/Svelte -> .vox`). | Ships only if Arm B beats compiler + base Arm A (`p < 0.05`) |
| `predict` | `experimental_gated` | Next-action / completion prediction over active workspace traces. | Requires paired held-out win (`p < 0.05`) and zero collateral regression |
| `embedder` | `tier1_retrieval` | `Qwen3-Embedding-0.6B` semantic retrieval and calibrated Tier-1 routing index (`vox-search`). | `ECE < 0.06` + retrieval MRR/recall gate |
| `tool-selection`, `argument-generation` | `retired` | Replaced by Tier-1 `GLiNER2.5-Decide` + KV-safe monotonic shortlisting + `SchemaShield-Lite` + `harness`. | Must not receive standalone QLoRA training lanes |
| `css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm` | `forbidden` (8 compiler-owned) | 100% owned deterministically by `vox-codegen`, `vox-sql`, `vox-deploy-codegen`, `vox-tauri-codegen`, `vox-diagram`, and `visus_review`. | Hard-blocked by `vox ci spoke-policy-guard` |

---

## 4. Six Destination Hubs & CVE / Precision Contract

Every trained adapter and quantized checkpoint targets six verified serving destinations with strict minimum runtime pins and quantization bans.

| Hub | Runtime / Version Pin | Key Serving Mechanism | Artifact & Precision Contract |
| --- | --- | --- | --- |
| **1. HF Hub** | Canonical SafeTensors + PEFT (`hub_sync.rs`, `peft_export.rs`) | Versioned model/adapter distribution (`crates/vox-populi/src/mens/hub_sync.rs`, `peft_export.rs`) | Canonical `BF16` / `FP16` LoRA weights + Candle v3 metadata (`adapter_schema_v3.rs`) |
| **2. oMLX** | `mlx >= 0.32.5`, `mlx-lm >= 0.32.2`, **`!= 0.31.0`** | Apple Silicon `127.0.0.1:8000`, `EnginePool` multi-LoRA, tiered RAM + Safetensors-SSD KV cache | MLX `adapter_config.json` + `adapters.safetensors`; 1-GPU Metal mutual exclusion with Candle train |
| **3. vLLM** | `vLLM >= 0.35.0` | Continuous batching, APC prefix caching, multi-LoRA, Phase-2 `aLoRA` (`t_invoke`) | `BF16` base + PEFT LoRA; `>= 0.35.0` enforces patched CVE and `aLoRA` boundary support |
| **4. SGLang** | `SGLang >= 1.0.0` | RadixAttention KV tree sharing and constrained FSM/schema decoding | `BF16`/`FP8` verified serving weights + PEFT LoRA adapters |
| **5. llama.cpp + `vox-quantize`** | `llama.cpp > 55abc39` + `crates/vox-quantize` | Edge/CPU/hybrid GGUF & GGML-in-SafeTensors (`crates/vox-quantize/src/write.rs`, ADR-043) | Allowed quants strictly **`Q8_0`** and **`Q4_K_M`** only |
| **6. Native Candle + `PopuliMesh`** | Candle `:11435` + `vox-plugin-populi-mesh` | Local Rust daemon on `:11435` + `iroh` QUIC `PopuliMesh` (`crates/vox-plugin-populi-mesh/src/mesh.rs`) | `Q8_0` / `Q4_K_M` GGML-SafeTensors or `BF16` base + Candle v3 QLoRA |

### 4.1 Hard Quantization & Precision Bans

The export and serving validation gates reject the following configurations with zero overrides:

1. **Banned Low-Bit Quantizations (`Q3_*`, `Q2_*`):** Sub-4-bit k-quants degrade structured `.vox` syntax, Rust lifetimes, and JSON tool-call fidelity unacceptably and are banned across `vox-quantize` and `llama.cpp`.
2. **Banned `mxfp4`:** Microscaling `mxfp4` checkpoints are banned from MENS hub exports due to cross-backend kernel divergence on non-Blackwell/consumer targets.
3. **Banned `NF4-on-BF16` Mismatches:** Serving or merging `NF4` training storage directly atop mismatched `BF16` adapter/merge assumptions without canonical dequantization or `Q8_0`/`Q4_K_M` re-quantization is rejected.
4. **Banned `mlx-lm == 0.31.0`:** Pinning `mlx >= 0.32.5` and `mlx-lm >= 0.32.2` (`!= 0.31.0`) avoids known KV-cache/LoRA loading defects and CVE exposure in `0.31.x`.

---

## 5. Six-Gate Zero-Regret Training Pipeline (`G0`–`G5`)

MENS v11.8 replaces ad-hoc hyperparameter sweeps with a sequential six-gate pipeline (`G0`–`G5`) that stops wasted compute before full-scale `4B`/`9B`/`27B` runs start.

| Gate | Name | Mandatory Entry & Pass Criteria | Failure Disposition |
| --- | --- | --- | --- |
| **`G0`** | **Data & 4-Layer Semantic Decontamination** | `HeldoutFirewall` freeze (`contracts/eval/heldout-digests.v1.json`); 4-layer decontamination; `n >= 105` eval suite + sealed confirmation split; `--max-anchor-ratio` stratified cap. | Hard abort before training; quarantine contaminated rows. |
| **`G1`** | **`0.8B` Canary-First Preflight** | Run `0.8B` canary with `--use-rslora` LR correction, causal `SyntaxSpan` alignment check, and `effective_batch_seqs <= 16`. | Abort before `4B`/`9B`/`27B` allocation if loss/KL or span alignment fails. |
| **`G2`** | **Reference-Anchored Training (`SFT+KL` / `RPO`)** | Frozen-base `qlora_rs::with_lora_disabled` forward-KL (`--kl-beta`), Reference-Anchored RPO (`--dpo-beta`), and post-`</think>` line-LCS `--diff-focus-weight`. | Halt on KL divergence spike or checkpoint-digest mismatch. |
| **`G3`** | **Tri-State Relative Gate & 3-Attempt Ledger** | Paired eval on `n >= 105` primary suite + sealed confirmation split (`McNemar p < 0.05`, `0` collateral regressions); ledger caps retries at `3`. | `PASS` -> `G4`; `INCONCLUSIVE_RETRY` (if `< 3`); `FAIL_RETIRE` -> freeze spoke for root-cause fix. |
| **`G4`** | **Multi-Hub Export & Precision Verification** | Emit Candle v3 (`adapter_schema_v3.rs`), MLX (`adapters.safetensors`), PEFT (`peft_export.rs`), and `vox-quantize` `Q8_0`/`Q4_K_M`; enforce hard bans (`Q3_*`, `Q2_*`, `mxfp4`, NF4-on-BF16). | Reject export on schema, digest, or precision ban violation. |
| **`G5`** | **Serving Promotion & Phase-2 `vLLM` `aLoRA`** | Publish to HF Hub, load in `oMLX`/`vLLM >= 0.35.0`/`SGLang >= 1.0.0`/`llama.cpp > 55abc39`/Candle `:11435` + `PopuliMesh`, and activate Phase-2 `vLLM` `aLoRA` at $t_{\text{invoke}}$. | Roll back to prior pinned digest on latency, calibration, or health failure. |

**Post-training method choice.** LoRA SFT on a multi-corpus mix is the default (`r = 16–32`, `alpha = 2r`, all-linear incl. MLP, LR about `10x` full fine-tuning, `3%` warmup then cosine, prompt-masked loss); grow data along `500 -> 1,500 -> 5,000` and stop when doubling adds `< 1–2 pp`. Online RLVR/DAPO runs only after SFT passes, on fresh prompts, to remove residual format leakage or tool hallucination (`CANARY-06`). Offline DPO is not used to teach capability; the `G2` `--dpo-beta` term is Reference-Anchored RPO, which stays SFT-anchored and draws its pairs from compiler-verified error-to-fix traces, so the "static pairs cannot explore" objection to DPO does not apply. Plain DPO stays limited to tone, UX style and refusal tuning. Fine-tune only to teach what pretraining lacks (`.vox` grammar, compiler repair), never to bake in a long system prompt: prefix caching is cheaper and keeps rules editable.

### 5.1 Four-Layer Semantic Decontamination (`G0`)

Before any corpus enters `build-rust-spoke-mix` or spoke SFT/RPO mixing, `HeldoutFirewall` enforces four decontamination layers against both the `n >= 105` public held-out suite and the **sealed confirmation split**:

1. **Layer 1 — Exact & Normalized Hash Deduplication:** `BLAKE3` / normalized whitespace-stripped hash matching against all held-out prompts, signatures, and reference bodies.
2. **Layer 2 — AST & Structural Near-Duplicate Filtering:** `syn` / `vox-compiler` normalized AST fingerprinting to catch variable-renamed copies of held-out tasks.
3. **Layer 3 — Semantic Embedding Similarity Cutoff:** `Qwen3-Embedding-0.6B` cosine similarity screening against held-out problem statements and solutions.
4. **Layer 4 — Identifier & Test-Assertion Leakage Scrub:** Strips `#[cfg(test)]`, `#[test]`, doctests, and hidden signature/test tokens (including `row.rejected` checks prior to `--diff-focus-weight` span generation).

### 5.2 `--use-rslora` $5.66\times$ LR Correction & Batch Invariant (`G1`/`G2`)

In `crates/vox-plugin-mens-candle-metal/src/candle_qlora_train/finalize.rs`, `crates/vox-plugin-mens-candle-core/src/adapter_schema_v3.rs`, and `crates/vox-populi/src/mens/peft_export.rs`:

- Standard LoRA scales updates by $\alpha / r$, whereas rank-stabilized LoRA (`--use-rslora`) scales by $\alpha / \sqrt{r}$ (so `effective_lora_alpha` exports $\alpha \sqrt{r}$ when downstream runtimes expect standard LoRA scaling).
- For rank $r = 32$ and $\alpha / r = 2.0$ ($\alpha = 64$, with $r \le 32$), switching to `use_rslora = true` multiplies the effective adapter step scale by $\sqrt{32} \approx 5.66\times$ relative to $\alpha / r$. Unadjusted learning rates overshoot base priors immediately, so v11.8 requires explicit **$5.66\times$ LR downward correction** alongside **`effective_batch_seqs <= 16`** (`micro_batch_size * grad_accum_steps <= 16`) on `0.8B` canary runs (`G1`) and full spoke runs (`G2`).

### 5.3 Tri-State Relative Gate, `n >= 105`, and 3-Attempt Anti-Head-Banging Ledger (`G3`)

To eliminate both under-powered `80`-task noise and blind multi-day tuning loops:

- **Statistical Power (`n >= 105` + Sealed Confirmation Split):** Primary evaluation suites require `n >= 105` paired problems to stabilize McNemar discordant-pair power (`p < 0.05`). Candidates passing the primary suite must also clear an untouched **sealed confirmation split** to detect subtle suite overfitting.
- **Tri-State Decision:**
  - `PASS`: Beats frozen base on primary + sealed confirmation (`McNemar p < 0.05`) with zero collateral regression across sibling spokes.
  - `INCONCLUSIVE_RETRY`: Directional gain without reaching `p < 0.05` and without regression; permits one structured corpus/objective adjustment if ledger attempts `< 3`.
  - `FAIL_RETIRE`: Regresses base capability (`losses > gains` or collateral failure) or exhausts attempts.
- **3-Attempt Ledger:** Each spoke hypothesis is limited to **3 consecutive failed/inconclusive attempts**. Hitting attempt `3` locks further training launches on that spoke until an architectural/corpus defect is diagnosed and recorded.

### 5.4 Phase-2 `vLLM` Activated-LoRA (`aLoRA`) at $t_{\text{invoke}}$ (`G5`)

Standard LoRA swaps invalidate or re-compute prefix KV caches when switching intrinsics mid-conversation. In Phase 2 on `vLLM >= 0.35.0`, lightweight harness/verification intrinsics activate via **Activated-LoRA (`aLoRA`)** strictly at the invocation token boundary $t_{\text{invoke}}$:

- Pre-$t_{\text{invoke}}$ tokens (system prompt, `VOX.md`, monotonic MCP tool shortlist, conversation history) remain computed solely under the shared frozen base hub KV cache (`0` re-prefill).
- Only tokens at and after $t_{\text{invoke}}$ evaluate the lightweight intrinsic adapter weights, preserving `< 5s` repeat TTFT across multi-spoke and harness-verification transitions.
