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

| Model | Held-out pass@1 | Weights | Peak memory | Serving VRAM | Hub | Repo | Live Demo |
|---|---|---|---|---|---|---|---|
| **Vox Mens 4B** | **5/8 (62.5%)** | PEFT + Candle Adapter | 27007 MiB | not recorded | published `v2` | [ns/vox-mens-qwen3.5-4b](https://huggingface.co/ns/vox-mens-qwen3.5-4b) | [Open 4B](https://huggingface.co/spaces/ns/vox-mens-playground?model=ns/vox-mens-qwen3.5-4b) |

Off-the-shelf models often guess Rust or TypeScript syntax when asked for Vox; Vox Mens models specialize in valid Vox code so you can run locally on Windows, Linux, or Mac — or pair them underneath a larger cloud model for big-picture planning.



## How Vox Mens works

Vox Mens is built around a **Hub-and-Spoke** architecture so one local base model can handle multiple coding skills without downloading a separate multi-gigabyte model for each job:

- **One shared base model, small swappable adapters:** Instead of shipping separate full models for `.vox` coding, tool calling, and Rust, Vox Mens keeps one base model loaded in memory and swaps in lightweight specialist adapters only when a task needs them.
- **Quality gates only ship adapters that actually win:** Before any adapter is published, it is tested head-to-head against its unadapted base model on live tasks. If the base model already scores higher — or if a fine-tuned adapter's gain is not statistically clear — the orchestrator keeps routing to the base model automatically.
- **Shared prompt caching speeds up multi-turn sessions:** Reusing the cached system prompt across turns cuts median reply time by ~36% (`1.8s → 1.2s`) while producing bit-identical outputs.

![Vox Mens multi-spoke architecture](assets/spokes-architecture.jpg)

![How each base model scores on tool calling and Rust](assets/spokes-overview.svg)

| Spoke | Status | What it does & why | Live scores & routing decision |
|---|---|---|---|
| `vox-lang` | Published adapter | Writes, fixes, and explains full-stack Vox files — database tables, backend handlers, web views, and workflows — so local models do not guess syntax from other languages. | Published across the size ladder (`0.8B`–`27B`); every release must pass compiler checks on 52 unseen Vox tasks without hurting general math or reasoning. |
| `harness` | Uses base model (gate held adapter) | Handles multi-turn tool calling, error recovery, and refusing out-of-scope requests in one unified loop; kept on the strongest base model until a fine-tuned adapter clearly beats it. | Unadapted Qwen3.5-9B solves 61/72 (84.7%) of 72 multi-turn tool tasks (FrogNano-4B solves 55/72 (76.4%)). Our quality gate held the fine-tuned adapter until it beats the base model by a statistically clear margin. |
| `rust` | Uses base model (gate held adapter) | Writes and repairs standalone Rust functions with unit tests; kept on the strongest base model until fine-tuning beats the base on live compile-and-test checks. | Unadapted Qwen3.5-9B solves 30/40 (75.0%) of 40 standalone Rust coding tasks (FrogNano-4B solves 22/40 (55.0%)). Fine-tuned adapters scored lower on compile-and-test checks, so the quality gate keeps routing to the base model. |
| `tool-selection` | Merged into mono harness | Merged into the unified harness spoke after head-to-head tests showed a single end-to-end tool loop is far more reliable than splitting tool choice from argument filling. | Scored 28/72 (38.9%) on multi-turn tool tasks — lower than the unified loop, so this split spoke was retired into `harness`. |
| `argument-generation` | Merged into mono harness | Merged into the unified harness spoke after head-to-head tests showed a single end-to-end tool loop outperforms separate argument-filling adapters. | Scored 44/72 (61.1%) on multi-turn tool tasks — lower than the unified loop, so this split spoke was retired into `harness`. |
| `embedder` | Active (built-in search) | Finds the right tools and skills for a prompt by semantic similarity so the orchestrator only loads relevant definitions into context. | Active using `Qwen/Qwen3-Embedding-0.6B` on `POST /v1/embeddings` to retrieve relevant tools and skills before each turn. |

### Base model comparison (tool calling & Rust)

| Base Model | License | Multi-turn tool tasks (72) | Rust coding tasks (40) | Routing & quality-gate decision |
|---|---|---|---|---|
| `Qwen/Qwen3.5-9B` | `apache-2.0` | 61/72 (84.7%) | 30/40 (75.0%) | Active base model; tool adapter (57/72, 79.2%) held because it scored below the base model; Rust adapter (23/40) held because it scored below the base model |
| `microsoft/FrogNano-4B-2609` | `apache-2.0` | 55/72 (76.4%) | 22/40 (55.0%) | Active base model; tool adapter (52/72, 72.2%) held because it scored below the base model |
| `Qwen/Qwen3.5-4B` | `apache-2.0` | 54/72 (75.0%) | 20/40 (50.0%) | Active base model; tool adapter (55/72, 76.4%) held until it clearly beats the base model; Rust adapter (16/40) held because it scored below the base model |
| `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B` | `mit` | 26/72 (36.1%) | 17/40 (42.5%) | Not recommended — scores far below Qwen3.5-9B on both tool calling and Rust |

- **Shared prompt cache:** Reusing the cached system prompt cuts median reply time by `35.9%` (`1.8s` → `1.2s`, `1.56x` faster, `7680` cached tokens reused) with `12/12` identical outputs.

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

## How every size improves together

- **Verified by the compiler and live tests ([public eval dataset](https://huggingface.co/datasets/ns/vox-mens-eval-vox-lang-bench)):** Every published checkpoint must write compiling `.vox` code on 52 unseen tasks without losing ground on general math or reasoning, and is also tracked on a harder 166-task [execution-verified benchmark](https://voxlang.org/reference/mens-models/#execution-verified-benchmark) where generated programs must run and pass real assertions.
- **One clean corpus lifts the entire ladder ([public training dataset](https://huggingface.co/datasets/ns/vox-mens-data-vox-lang)):** Every new `.vox` example, compiler-fix trajectory, and reasoning trace is checked by the Vox compiler, live test assertions, and anti-leakage filters before entering training — so each data upgrade improves `0.8B`, `2B`, `4B`, `9B`, and `27B` together ([how the flywheel works](https://voxlang.org/reference/mens-models/#improving-every-size-organically)).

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