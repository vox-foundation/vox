---
phase: 573
plan: 573-01..573-05
status: in_progress
requirements: [HARN-01, HARN-02, HARN-03, HARN-04]
---

# Phase 573 Plan: `harness` Mono vs. Decomposed Bake-Off, Challenger Bases & Embedder Wire-Up

## Wave 1 (`[PARALLEL-SAFE]`, CPU Code Before GPU Jobs)
- **573-01 (`HARN-04`):** Wire `Qwen/Qwen3-Embedding-0.6B` (`/v1/embeddings` in `vox mens serve` / `vox_actor_runtime::llm::llm_embed`, zero `candle-*` edge in `vox-search`, `vox-arch-check` clean) and verify top-$k$ tool/skill retrieval recall on `mens/data/agent_episodes/tool-catalog.v1.json`.

## Wave 2 (`[SEQUENTIAL]`, 1-GPU Metal QLoRA Bake-Off & Challengers)
- **573-02 (`HARN-01`):** Train mono `harness` (`mens/data/train_mixed_harness.jsonl`, `3,500` rows, `W-BFD`, `seq_len=2048`, `--lora-exclude-lm-head`) vs. decomposed `tool-selection` (`1,248` rows) + `argument-generation` (`1,116` rows) sequentially on `Qwen/Qwen3.5-4B` (`1` GPU process at a time), evaluating each on live `72`-episode `agent_episodes` + `--sequential` collateral.
- **573-03 (`HARN-02`):** Scale the winning `4B` topology to `microsoft/FrogNano-4B-2609` (Apache-2.0 challenger that beat `Qwen3.5-4B` on both baselines) and `Qwen/Qwen3.5-9B`, recording paired before/after episode deltas, latency, and `MiMo-V2.6-Distill-Qwen-9B` challenger disqualification/evidence in `contracts/reports/mens-v97-harness-bakeoff.json`.

## Wave 3 (`[SEQUENTIAL]`, Router & Profile Closure)
- **573-04 (`HARN-03`):** Retire the losing harness topology from active `mens/config/domain-profiles.yaml` training targets, update `domain-profiles.yaml` + `domain_router.rs` agentic pointers strictly to gate-passed bases, and verify `vox-populi` + `vox-ml-cli` + `vox-arch-check`.
