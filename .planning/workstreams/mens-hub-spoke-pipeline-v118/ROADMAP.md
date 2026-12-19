# Roadmap: Vox — Milestone `v11.8` (`mens-hub-spoke-pipeline-v118`)

## Overview

Milestone `v11.8` overhauls Vox's entire hub-and-spoke architecture, 4-tier execution triage, corpus decontamination/construction pipeline, constrained decoding, 6-hub precision-matched serving stack, and `0.8B`-first canary training loop before any expensive multi-epoch `>= 2B` GPU training starts. Continuing after `v11.7`'s reserved phase range (`662–669`), `v11.8` spans **Phases `670–677`** inside its isolated workstream (`mens-hub-spoke-pipeline-v118`).

## Phases

- [x] **Phase 670: SSOT Collapse, Tri-State Relative Gate, 3-Attempt Ledger & Corpus Audit** (`SSOT-01..06`, `GATE-10..15`, `CORP-02`)
- [x] **Phase 671: 4-Layer Semantic Decontamination, Clean Corpus Rebuild & `n >= 105` Suites** (`CORP-01..06`)
- [x] **Phase 672: 4-Tier Execution Triage, RTK Pruning, Calibrated Tier-1 Router & SchemaShield-Lite** (`TRIAGE-01..06`)
- [x] **Phase 673: Control-Plane Star Topology, Meta Rule-of-2, MCP Pinning & Offline Privacy Ledger** (`CTRL-01..06`)
- [x] **Phase 674: Full-Module Grammar Export, Unconstrained `<think>` & Discriminator-First Schemas** (`GRAM-01..05`)
- [x] **Phase 675: Six-Hub Hardening, 2-Step Precision-Matched Quantization & Live-Endpoint Promotion** (`HUBS-01..07`)
- [x] **Phase 676: `.vox` Canary Runner, `v9.9` Re-Gate Postmortem & `0.8B` `G4`/`G5` Canary Gate** (`CANARY-01..04`)
- [x] **Phase 677: Ladder Escalation (`2B -> 4B -> 9B -> 27B`), Post-SFT RLVR Cleanup & `vLLM` aLoRA Prototype** (`CANARY-05..07`)

## Phase Details

### Phase 670: SSOT Collapse, Tri-State Relative Gate, 3-Attempt Ledger & Corpus Audit
- **Goal:** Eliminate spoke/preset split-brain, enforce `effective_lora_lr` and precision-compatibility contracts, land the tri-state relative gate (`PASS | FAIL | INCONCLUSIVE` + power) and 3-attempt ledger in `vox-eval`, publish the `v11.8` SSOT docs, and audit all existing corpora before changing a single training row.
- **Success Criteria:**
  1. `spoke-policy-guard`, `hub_card`, `domain_profiles`, `spoke_validate`, and `external_serving_handoff` tests pass green on `vox-populi`.
  2. `relative_gate` and `attempt_ledger` tests pass green in `vox-eval` (null control, `v9.9` 4B exact `p = 0.0096`, under-powered `n=24` -> `Inconclusive`, `D-1` non-burning re-gates/caps, `rslora` $5.66\times$ LR preflight block).
  3. `docs/src/architecture/mens-hub-spoke-pipeline-v118-ssot-2026.md` passes `vox-doc-pipeline --lint-only` and `vox-arch-check` exits `0`.
  4. `CORPUS-AUDIT.json` catalogs every JSX/React leak, route overlap, starved VUV primitive, and under-powered suite.

### Phase 671: 4-Layer Semantic Decontamination, Clean Corpus Rebuild & `n >= 105` Suites
- **Goal:** Upgrade `HeldoutFirewall` with Type-2 AST + `Qwen3-Embedding-0.6B` cosine screening, replace `RECIPE.md` with deterministic `build-spoke-dataset`, purge legacy JSX/React, enforce all 30 VUV primitives (`scroll_region >= 15`), add Hammer/CIPR randomization, and expand primary eval suites to `n >= 105` + sealed confirmation splits.

### Phase 672: 4-Tier Execution Triage, RTK Pruning, Calibrated Tier-1 Router & SchemaShield-Lite
- **Goal:** Wire `<25 ms` RTK stdout pruning with `.vox/cache/tee/`, populate all `31/31` HIR `correction_hint` cards, move `SelectionIntent` routing to calibrated Tier-1 encoders (`ECE < 0.06`), preserve KV caches with monotonic MCP tool shortlisting, add `SchemaShield-Lite` pre-call validation + 1-shot repair, and add `LFM3-1.7B` / Apple `SystemLanguageModel` edge hooks.

### Phase 673: Control-Plane Star Topology, Meta Rule-of-2, MCP Pinning & Offline Privacy Ledger
- **Goal:** Enforce `max_chain_depth = 1`, `<= 7` workers, single-file `.vox` `Inline`, Kernel/User tool isolation, Meta Rule-of-2 session scoping, `BLAKE3` MCP `tools/list` pinning, `--offline` loopback socket guard + `GET /v1/privacy/ledger`, and CI `InjecAgent`/red-team checks.

### Phase 674: Full-Module Grammar Export, Unconstrained `<think>` & Discriminator-First Schemas
- **Goal:** Replace `gbnf.rs` stub with full-module/script IR lowering (`llguidance`/GBNF/XGrammar-2), keep `<think>...</think>` unconstrained, and enforce position-0 discriminator/reasoning + `": "` JSON schema spacing.

### Phase 675: Six-Hub Hardening, 2-Step Precision-Matched Quantization & Live-Endpoint Promotion
- **Goal:** Enforce 2-step `16-bit dequantize + fuse -> Q8_0 / Q4_K_M / MLX-4bit affine` across all 6 hubs, hard-ban `Q3_*`/`Q2_*`/`mxfp4`/NF4-on-BF16, pin CVE-patched engine versions, require live-endpoint `eval-gate` + OOS refusal parity + LoRA backdoor scans before HF promotion, and separate training peak from serving VRAM on Hub cards.

### Phase 676: `.vox` Canary Runner, `v9.9` Re-Gate Postmortem & `0.8B` `G4`/`G5` Canary Gate
- **Goal:** Automate `G1 -> G2 -> G4 -> G5` in `scripts/mens-canary-pipeline.vox`, produce the `v9.9` batch re-gate postmortem, clear the `2`-min `0.8B` micro-overfit and `500/1500/5000` learning-curve canary on `spoke:vox-lang`/`oratio` and `4B` floor canary on `vox-arch`/`harness`.

### Phase 677: Ladder Escalation (`2B -> 4B -> 9B -> 27B`), Post-SFT RLVR Cleanup & `vLLM` aLoRA Prototype
- **Goal:** Escalate gate-passed recipes up `2B -> 4B -> 9B -> 27B` under the 3-attempt ledger + sealed confirmation split, run targeted post-SFT RLVR/DAPO only for residual leakage, and prototype late-prompted `vLLM v0.35.0` aLoRA ($t_{\text{invoke}}$ KV sharing) once `>= 2` spokes promote.
