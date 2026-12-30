---
title: "Mens LoRA / adapter ownership (vox-tensor vs vox-populi)"
description: "Official documentation for Mens LoRA / adapter ownership (vox-tensor vs vox-populi) for the Vox language."
category: "Language Reference"
training_eligible: true

schema_type: "TechArticle"
code_anchors:
  - "crates/vox-tensor/src/lib.rs"
  - "crates/vox-populi/src/lib.rs"
---

# Mens LoRA / adapter ownership (vox-tensor vs vox-populi)

## Split

| Crate / tree | Owns | Do **not** duplicate here |
|--------------|------|-------------------------|
| **`vox-tensor`** | JSONL data loaders and training-pair types only. Its LoRA math was removed on 2026-05-08. | Any LoRA or adapter code. |
| **`vox-populi`** `crates/vox-populi/src/mens/tensor/` | **`FineTuneContract`**, execution planner, preflight and training config. The Burn LoRA graph and its `*.bin` merge were removed. | Kernel code — that belongs to the `vox-plugin-mens-candle-*` plugins. |
| **`vox-populi`** `candle_qlora_*`, `qlora_preflight`, `adapter_schema_v3` | **Candle + qlora-rs** QLoRA train/export, **v2/v3** adapter manifests, **`merge-qlora`**, HF shard/key inventory. | A second merge path. |

## Drift guard

- Any change to **LoRA scaling** (`alpha/rank`), **merge equation**, or **adapter tensor naming** must either touch **one** canonical implementation and call sites, or be documented as an intentional fork with a test linking both behaviors.
- PRs touching both trees: use [`mens-llm-pr-checklist.md`](../archive/research-2026-q1/mens-llm-pr-checklist.md) and add/adjust a **regression test** in the kernel that actually runs the changed path (`cargo test -p vox-populi --features mens-train …`).

## Related

- [`mens-training.md`](mens-training.md) — CLI, kernels, manifests, CI commands.
- [`hf-finetune-capability-matrix.md`](../archive/research-2026-q1/hf-finetune-capability-matrix.md) — supported combos.
- [Nomenclature migration map](../archive/research-2026-q1/nomenclature-migration-map.md) — retired **`vox-mens`** crate name.


