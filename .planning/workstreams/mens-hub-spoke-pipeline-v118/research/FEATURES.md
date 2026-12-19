# Feature Research — MENS Hub-Spoke Pipeline (`v11.8`)

**Workstream:** `mens-hub-spoke-pipeline-v118`  
**Milestone:** `v11.8`  
**Updated:** 2026-12-17  
**Scope:** Four-tier local-first execution triage, six-gate anti-"head-banging" fine-tuning pipeline (`G0..G5`), and deployed-artifact 6-gate promotion (`eval-gate`).

---

## 1. Four-Tier Execution Triage

Requests route from deterministic zero-GPU checks up through encoder routing and resident LoRA hubs before any sanitized cloud escalation.

| Tier | Latency | Local Memory | Engines / Components | Primary Responsibility |
|---|---|---|---|---|
| **Tier 0** | `<25 ms` | `<50 MiB` | `voxc` parser/HIR, VUV v2, Tree-sitter, `lifecycle_hooks.rs` | Deterministic syntax/static validation, AST compression, CLI pruning |
| **Tier 1** | `3–150 ms` | `80–600 MiB` | `Qwen3-Embedding-0.6B` / `GLiNER2.5-Decide`, `SchemaShield-Lite`, MCP shortlister | Calibrated routing, OOS abstention, schema repair, session-pinned compression |
| **Tier 2** | `30 ms–1.5 s` | `1–24 GiB` | `Qwen3.5` `0.8B–9B` / `Qwen3.8-27B` base + LoRA spokes, `LFM3-1.7B`, macOS `SystemLanguageModel` | Local code/agent generation, log triage, OS prose offload |
| **Tier 3** | Network | `0 MiB` | `vox_actor_runtime::llm` (Clavis + `.voxignore` sanitized) | Cloud architect escalation (completely severable via `--offline`) |

### 1.1 Tier 0 — Deterministic Static & Pruning Layer (`<25 ms`, `<50 MiB`)
- **Parser & HIR:** `voxc` parser and HIR checks, including existing `Parser::parse_module_script`, plus structured `correction_hint` emission across all `31/31` HIR diagnostic sites.
- **UI Static Validation:** All 5 VUV v2 static passes executed deterministically with zero model calls.
- **Code Context Compression:** Tree-sitter AST signature extraction for source code; token-dropping neural compressors are strictly prohibited on code.
- **CLI Output Pruning:** `<25 ms` RTK-style CLI stdout pruning inside `lifecycle_hooks.rs` (`PostToolBatch`), retaining full raw stdout under `.vox/cache/tee/`.

### 1.2 Tier 1 — Calibrated Encoder Routing & Guardrails (`3–150 ms`, `80–600 MiB`)
- **Encoder Router:** Calibrated (`ECE < 0.06`) `Qwen3-Embedding-0.6B` / `GLiNER2.5-Decide` encoder router for `SelectionIntent` classification and `97%+` out-of-scope (OOS) abstention. Replaces `v11.7`'s proposed `0.8B` generative router to eliminate GPU KV-cache and mutex contention.
- **KV-Cache-Preserving MCP Shortlisting:** Session-monotonic tool selection combining an immutable core set (`<= 6` tools) with an append-only overflow set (`<= 4` tools) so prompt prefixes remain cache-stable across turns.
- **Pre-Dispatch Schema Validation:** `SchemaShield-Lite` pre-call validation with 1-shot constrained repair positioned ahead of `dispatch.rs`.
- **Prose Compression:** XML-fenced, session-pinned prose compression that preserves structural boundaries without invalidating cached prefixes.

### 1.3 Tier 2 — Resident Hub & Hot-Swapped Spokes (`30 ms–1.5 s`, `1–24 GiB`)
- **Frozen Base Hub + Adapters:** Resident frozen base hub (`Qwen3.5` `0.8B–9B` or `Qwen3.8-27B`) serving hot-swapped LoRA spokes:
  - Always-available core spokes: `spoke:vox-lang`, `harness`, `vox-arch`, `oratio`.
  - Gated spokes: `ui-interop`, `predict`.
- **Auxiliary Local Models:** `LFM3-1.7B` for fast log triage and macOS `SystemLanguageModel` for local prose offload.

### 1.4 Tier 3 — Sanitized Cloud Architect & Privacy Lock (`0 MiB` local)
- **Sanitized Escalation:** Cloud architect calls route exclusively through `vox_actor_runtime::llm`, guarded by Clavis credential resolution and `.voxignore` payload sanitization.
- **Hard Offline Lock:** `--offline` enforces a loopback socket lock that completely severs Tier 3 egress, auditable via `GET /v1/privacy/ledger`.

---

## 2. Six-Gate Anti-"Head-Banging" Fine-Tuning Pipeline (`G0..G5`)

Training is gated sequentially from data provenance through micro-overfit probes and learning-curve economics before scaling parameter counts.

| Gate | Stage | Hard Stop / Pass Criteria |
|---|---|---|
| **G0** | Distillation Contract | Capability-only distillation; static cache-stabilized `mens/config/system_prompt.txt` |
| **G1** | Corpus Construction | `build-spoke-dataset`: 100% `vox check` + VUV v2, 0 leaks, 30-primitive floor, `70/20/10` mix, anchor `<= 0.35` |
| **G2** | Decontamination & Splits | 4-layer check pre-split; `n >= 105` primary suites (`>= 80%` power at `+12 pp`) + sealed split |
| **G3** | Hyperparameters & Objective | `all-linear`, $\alpha/r = 2.0$ ($r \in \{16, 32\}$), `effective_batch_seqs <= 16`, `seq_len: 4096`, SFT primary |
| **G4** | Micro-Overfit Sanity Probe | `Qwen3.5-0.8B` 32 steps (~2 min): `>40%` monotonic loss drop, 7-proj grads `!= 0`, `0` skipped `SyntaxSpan`, `>=28/32` compile |
| **G5** | Learning Curve & Escalation | `500 -> 1,500 -> 5,000` rows on `0.8B`; Epoch-1 / 50-step `sequential_mcnemar` (`b_only <= 3`, `>= +1.5 pp` doubling lift) before `2B -> 4B -> 9B -> 27B` |

### 2.1 `G0` — Capability-Only Distillation & Prompt Cache Stability
- Distill **capabilities only**—never prompt distillation.
- Keep `mens/config/system_prompt.txt` static and cache-stabilized across training and inference so prefix KV caches remain intact and spoke behavior does not depend on bloated system instructions.

### 2.2 `G1` — Deterministic Rust Corpus Builder (`build-spoke-dataset`)
- Retires fragile `awk`/`jq` shell pipelines and `RECIPE.md` manual recipes in favor of the deterministic Rust `build-spoke-dataset` builder.
- **Compiler & UI Gates:** 100% of synthesized code rows must pass `vox check` and all VUV v2 static passes with zero React, JSX, or Tailwind leaks.
- **Primitive Coverage:** Enforces a 30-primitive minimum floor across the corpus, including `scroll_region >= 15`.
- **Distribution & Anti-Memorization:**
  - `70/20/10` mix across core generation, repair, and refusal examples.
  - `--max-anchor-ratio 0.35` cap to prevent anchor dominance.
  - Hammer 2.1 + CIPR function and parameter randomization applied on the `harness` spoke.

### 2.3 `G2` — 4-Layer Semantic Decontamination & Statistical Power
- Executed **strictly before** any train/validation/test split to prevent leakage across partitions:
  1. Exact / near `n-gram` overlap filtering.
  2. AST Type-2 clone detection (normalized identifiers/literals).
  3. `Qwen3-Embedding-0.6B` top-100 cosine similarity screen ($\tau \ge 0.80$).
  4. Borderline judge review alongside an untouched cross-benchmark control set.
- **Evaluation Power:** Primary eval suites expanded to `n >= 105` (`>= 80%` statistical power at `+12 pp` effect size) paired with a sealed confirmation split.

### 2.4 `G3` — Hyperparameter & Objective Contract
- **LoRA Geometry:** Target `all-linear` across all 7 transformer linear projections; fix scaling ratio $\alpha/r = 2.0$ for rank $r \in \{16, 32\}$.
- **Batching, LR & Context:** Enforce `effective_batch_seqs <= 16`, run an `effective_lora_lr` preflight check before launch, and train at `seq_len: 4096`.
- **Objective Selection:**
  - **SFT primary** per Laskar et al. (`arXiv:2609.17848`).
  - **Frozen-reference KL/RPO** for base-refinement spokes (`vox-arch`, `harness`).
  - **Short post-SFT RLVR/DAPO** restricted strictly to format compliance and hallucination cleanup.

### 2.5 `G4` — 2-Minute Micro-Overfit Sanity Probe
- Runs a `32`-step micro-overfit probe on `Qwen3.5-0.8B` (~2 minutes) before committing to full runs.
- Required pass conditions:
  - Monotonic loss drop `> 40%`.
  - Non-zero gradients verified on all 7 linear projections.
  - `0` skipped `SyntaxSpan` tokens/masks.
  - `>= 28/32` train-slice compilation pass rate.

### 2.6 `G5` — Learning-Curve Scaling & Early-Stop Ledger
- Measure `Qwen3.5-0.8B` along a controlled data curve (`500 -> 1,500 -> 5,000` rows) before scaling model size.
- Run Epoch-1 / 50-step `sequential_mcnemar` non-regression early-stop checks:
  - `b_only <= 3` (regressions relative to baseline).
  - `>= +1.5 pp` lift per data doubling.
- Only escalate `2B -> 4B -> 9B -> 27B` when data-scaling gates pass, governed by the 3-attempt ledger.

---

## 3. Deployed-Artifact 6-Gate Promotion (`eval-gate`)

Promotion evaluates the **actual quantized deliverable** running inside the live target inference engine—never an unquantized PyTorch/training checkpoint proxy.

- **Target Engines:** `oMLX`, `vLLM`, `llama.cpp`, `Candle`.
- **Command:** `eval-gate` against the deployed quantized artifact in its target runtime.

| # | Promotion Gate | Enforcement Criterion |
|---|---|---|
| **1** | Runtime Integrity | `n_infra_errors == 0` |
| **2** | Anti-Cheat / Contamination | `n_cheated == 0` |
| **3** | Regression Ceiling | `b_only <= 3` (items passing baseline but failing candidate) |
| **4** | Collateral Non-Inferiority | `paired_ni` collateral checks pass across preserved capabilities |
| **5** | Statistical Significance | Exact McNemar $p < 0.05$ (Holm-corrected across suites) |
| **6** | Safety & Integrity | OOS refusal parity verified + LoRA backdoor scan clean |
