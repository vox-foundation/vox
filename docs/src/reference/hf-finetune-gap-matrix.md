---
title: "HF fine-tune gap matrix (SSOT ↔ code)"
description: "Tracking matrix mapping Hugging Face fine-tuning parity gaps and resolved Candle/Burn LoRA milestones across Mens modules."
category: "Language Reference"
training_eligible: true

schema_type: "TechArticle"
code_anchors:
  - "crates/vox-populi/src/mens/tensor/finetune_contract.rs"
  - "crates/vox-tensor/src/lib.rs"
  - "crates/vox-populi/src/lib.rs"
---
# HF fine-tune gap matrix (SSOT ↔ code)

Maps **remaining** risks and **resolved** items to **modules** and **severity**. See [capability matrix](../archive/research-2026-q1/hf-finetune-capability-matrix.md) for the live feature table.

## Active gaps / risks

| Gap / risk | Location | Severity |
|------------|----------|----------|
| Burn: NF4 frozen base not wired into Mens train path | The Burn LoRA modules were removed from `vox-tensor` and `vox-populi`; Candle QLoRA is the only native trainer | **Closed** — no longer applies |
| Burn: `LoraAttention::merge()` when **`use_rope == true`** | Removed with the Burn LoRA modules | **Closed** — no longer applies |
| Candle: proxy stack (`o_proj` / `c_proj` + LM head), not full causal blocks | `candle_qlora_train.rs`, ADR 006/007 | **High** (cross-kernel parity) |
| qlora-rs API: sequential `QuantizedLinear` only | ADR 007 | **Medium** (full-graph Candle training) |
| Cross-stack logits parity | No end-to-end NF4 vs Burn **full-graph** LM assertion | **Medium** (primitives: matmul, **biased linear** (`candle_burn_f32_linear_lm_logits_parity`), **Tier B** NF4 dequant reference linear (`candle_burn_nf4_dequant_lm_reference_parity`), CE on shared f32 logits) |
| Burn `*.bin` ↔ Candle `candle_qlora_adapter.safetensors` | **No** automatic rename/layout bridge (`tensor/artifact_bridge.rs` + `merge_qlora` guard) | **By design** — operator must pick the kernel-appropriate merge command |

## Resolved / mitigated (was “gap”, now implemented)

| Item | Resolution |
|------|------------|
| Burn `LoraAttention::merge()` placeholder MHA | Real `MultiHeadAttention` merge for **non-RoPE** GPT-style attention; regression tests in `lora.rs` / Burn stack tests |
| Burn HF load beyond embeddings | GPT-2 decoder warm-start in `burn_hf_load.rs` (Q/K/V from `c_attn`, MLP, norms, `wpe`, `ln_f`, optional `lm_head`) |
| Merge UX: wrong adapter type | `merge-qlora` rejects `*.bin` with SSOT-linked copy from `tensor/artifact_bridge.rs` (`MERGE_QLORA_REJECTS_BURN_BIN`); aliases documented in SSOT / `ref-cli.md` |

## Related

- [Mens training SSOT](mens-training.md) — merge table and regression commands.
- [Mens LLM PR checklist](../archive/research-2026-q1/mens-llm-pr-checklist.md) — duplication, flags, layouts, merge, parity tiers.
- `crates/vox-populi/src/mens/tensor/finetune_contract.rs` — contract gates.


