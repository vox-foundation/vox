---
license: apache-2.0
library_name: vox
pipeline_tag: text-generation
language:
- en
spaces:
- ns/vox-mens-playground
tags:
- vox
- vox-mens
- qwen3-5
- qwen3-8
- qlora
- code
- conversational
- index
---
# Vox Mens — Open Models Trained to Write & Fix Vox Code

[Vox](https://voxlang.org) (`.vox`) is a full-stack language where one file defines your database tables, backend queries and mutations, web UI components, and workflows, then compiles to Rust and TypeScript. Because Vox is new, general-purpose models often hallucinate Rust, Python, or TypeScript syntax that fails `vox check`. **Vox Mens** (`0.8B` through `27B`) provides open-weights models fine-tuned specifically on valid `.vox` code so anyone on Windows, Linux, Mac, or Hugging Face Inference Providers can write and repair Vox locally or at low cost. Try them side by side in the [Vox Mens Playground Space](https://huggingface.co/spaces/ns/vox-mens-playground), or read more on [what MENS is](https://voxlang.org/reference/mens-models/#what-mens-is), [capability lanes](https://voxlang.org/reference/mens-models/#hub-and-spoke), and [release checks](https://voxlang.org/reference/mens-models/#gating).

![Vox Mens routing and release check overview](assets/overview.jpg)

*Overview diagram: large cloud models handle broad app architecture and research on the left, Vox Mens models (`0.8B` to `27B`) write `.vox` code locally or over hosted APIs in the center, and every published checkpoint must clear syntax, type, and math/logic checks on the right.*

## Available models

| Model | Held-out pass@1 | Weights | Peak memory | Hub | Repo | Live Demo |
|---|---|---|---|---|---|---|
| **Vox Mens 4B** | **5/8 (62.5%)** | PEFT + Candle Adapter | 27007 MiB | published `v2` | [ns/vox-mens-qwen3.5-4b](https://huggingface.co/ns/vox-mens-qwen3.5-4b) | [Open 4B](https://huggingface.co/spaces/ns/vox-mens-playground?model=ns/vox-mens-qwen3.5-4b) |

Off-the-shelf models often guess Rust or TypeScript syntax when asked for Vox; Vox Mens models specialize in valid Vox code so you can run locally on Windows, Linux, or Mac — or pair them underneath a larger cloud model for big-picture planning.



## Domain Spokes, Challengers & Gate Status

![Vox Mens multi-spoke architecture](assets/spokes-architecture.jpg)

![Vox Mens spoke baseline and challenger scores](assets/spokes-overview.svg)

| Spoke | Status | Purpose | Live Scores & Gate Decision |
|---|---|---|---|
| `vox-lang` | Published | Writes, fixes, and explains Vox database tables, backend handlers, web views, and workflows. | Primary published ladder spoke (`0.8B`–`27B`); release-gated on 52-task held-out + 3x128 collateral. |
| `harness` | Gated (Unadapted Base Active) | Mono agentic tool-calling and multi-turn workflow spoke; won the mono-versus-decomposed bake-off while the blocking McNemar gate holds adapters until statistically significant lift over the unadapted base. | Qwen3.5-9B 61/72 (84.7%); FrogNano-4B-2609 55/72 (76.4%); Qwen3.5-4B mono v2 54/72 -> 55/72 (76.4%) held at McNemar p=0.50 |
| `rust` | Gated (Unadapted Base Active) | Standalone Rust authoring spoke; the blocking compile-and-test McNemar gate holds adapters until execution-verified standalone Rust fine-tuning clears statistical significance. | Qwen3.5-9B 30/40 (75.0%); FrogNano-4B-2609 22/40 (55.0%); Qwen3.5-4B 16/40 blocked, Qwen3.5-9B 23/40 blocked |
| `tool-selection` | Retired | Retired decomposed tool-routing spoke; merged into the mono harness spoke after the agentic bake-off. | 28/72 (-36.1 pp vs base) — retired in favor of mono harness |
| `argument-generation` | Retired | Retired decomposed argument-filling spoke; merged into the mono harness spoke after the agentic bake-off. | 44/72 (-13.9 pp vs base) — retired in favor of mono harness |
| `embedder` | Wired | Dedicated bi-encoder embedding model for tool and skill retrieval over the OpenAI-compatible embeddings endpoint. | `Qwen/Qwen3-Embedding-0.6B` wired on `POST /v1/embeddings` |

### Challenger & Base Evaluation Matrix

| Base Model | License | `agent_episodes` (n=72) | `rust_bench` (n=40) | Spoke Adapter / Gate Status |
|---|---|---|---|---|
| `Qwen/Qwen3.5-9B` | `apache-2.0` | 61/72 (84.7%) | 30/40 (75.0%) | Unadapted base active; harness 57/72 blocked (-5.6 pp); rust 23/40 blocked (-17.5 pp) |
| `microsoft/FrogNano-4B-2609` | `apache-2.0` | 55/72 (76.4%) | 22/40 (55.0%) | Unadapted base active; harness 52/72 blocked (-4.2 pp) |
| `Qwen/Qwen3.5-4B` | `apache-2.0` | 54/72 (75.0%) | 20/40 (50.0%) | Unadapted base active; harness mono v2 54/72 -> 55/72 (76.4%) held (p=0.50); rust 16/40 blocked (-10.0 pp) |
| `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` | `mit` | 26/72 (36.1%) | 17/40 (42.5%) | Disqualified baseline (underperforms Qwen3.5-9B) |

- **Phase 570 Prefix-KV + DeltaNet Cache:** `-35.9%` p50 item latency (`1822 ms` → `1168 ms`, `1.56x` speedup), `7680` prefix tokens reused, `12/12` bit-exact greedy parity.

## Which model should I use

Even `27B` is a compact model compared to massive commercial cloud models (Claude, Gemini, GPT), so pick based on your hardware and what each tier actually does best:

| Job | Recommended Choice | Real Tradeoff |
|---|---|---|
| **Trying Vox in a browser or on any basic laptop** | **Vox Mens `0.8B` / `2B`** | Smallest download; runs on CPU or entry-level GPUs across Windows, Linux, and Mac for short functions, tables, and tests, with lower accuracy on multi-step logic. |
| **Everyday single-file `.vox` coding on a dev PC** | **Vox Mens `4B` / `9B`** | Practical sweet spot for laptops and desktops with a modest GPU (or hosted HF endpoints) when combining tables, queries, mutations, UI views, and workflows. |
| **Private local ceiling or zero-per-token team server** | **Vox Mens `27B`** | Strongest `.vox` accuracy in this open-weights family for high-VRAM GPUs or hosted routers when code cannot leave your infrastructure. |
| **Open-ended app design, hard algorithms & cross-repo planning** | **Large Cloud Models (`vox llm`)** | Much larger reasoning capacity for ambiguous specs and architecture — pair them to plan the feature while Vox Mens writes and fixes the `.vox` files. |

Among the verified published models, **Vox Mens 4B** currently leads held-out pass@1 at 62.5% (ties favor the smaller model):

```bash
vox mens hub pull --size 4B --namespace ns
```

## Held-out pass@1 by size

| Model | Base pass@1 | Vox Mens pass@1 |
|---|---|---|
| **Vox Mens 4B** | 2/8 (25.0%) | **5/8 (62.5%)** |

Every row compares the unadapted base checkpoint against the compiler-verified **Vox Mens** checkpoint on the same 52-task held-out suite ([methodology](https://voxlang.org/reference/mens-models/#held-out-pass-rate)) under `qwen3_non_thinking_codegen_v1`.

## Evaluation & organic flywheel

- **Two-stage evaluation (`vox-mens-eval-vox-lang-bench`):** Every published model must clear the 52-task release gate (`vox check` parse, typecheck, and anti-stub checks) plus 3×128 paired `<think>` McNemar reasoning checks (`gsm8k_think`, `math500_think`, `vox_think`) with zero statistically significant regression, and is tracked on the harder 166-task execution-verified [`heldout_bench_v2`](https://voxlang.org/reference/mens-models/#execution-verified-benchmark) suite where generated `.vox` code must execute multi-assertion `vox run --interp` test harnesses ([public eval dataset](https://huggingface.co/datasets/ns/vox-mens-eval-vox-lang-bench)).
- **Organic improvement across all sizes (`vox-mens-data-vox-lang`):** Rather than relying on unverified synthetic text or larger base weights alone, new `.vox` examples, `vox check` repair trajectories, and step-by-step `<think>` execution traces are gated 100% by the Vox compiler, interpreter assertions, and `< 0.40` 8-gram Jaccard anti-leakage checks — so each corpus upgrade ([public training dataset](https://huggingface.co/datasets/ns/vox-mens-data-vox-lang), [flywheel docs](https://voxlang.org/reference/mens-models/#improving-every-size-organically)) lifts `0.8B`, `2B`, `4B`, `9B`, and `27B` together.

## Links

- Docs page: [MENS models](https://voxlang.org/reference/mens-models/)
- Playground: [Vox MENS Playground Space](https://huggingface.co/spaces/ns/vox-mens-playground)
- Eval benchmark dataset: [ns/vox-mens-eval-vox-lang-bench](https://huggingface.co/datasets/ns/vox-mens-eval-vox-lang-bench)
- Verified training dataset: [ns/vox-mens-data-vox-lang](https://huggingface.co/datasets/ns/vox-mens-data-vox-lang)
- Training: [MENS training](https://voxlang.org/reference/mens-training/)
- Training data: [training data contract](https://voxlang.org/reference/mens-training-data-contract/)
- Serving: [MENS serving](https://voxlang.org/reference/mens-serving-ssot/)
- Source: [vox-foundation/vox](https://github.com/vox-foundation/vox)
- Machine-readable: `ladder_index.json` in this repository

This index is generated by `vox mens hub sync` from each size's records, and [how the cards are made](https://voxlang.org/reference/mens-models/#how-the-cards-are-made) is on the docs page.