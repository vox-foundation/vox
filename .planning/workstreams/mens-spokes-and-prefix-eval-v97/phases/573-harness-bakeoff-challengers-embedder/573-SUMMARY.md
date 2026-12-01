---
phase: 573
plan: 573-01..573-04
status: completed
completed_at: "2026-12-01T21:15:00Z"
requirements: [HARN-01, HARN-02, HARN-03, HARN-04]
---

# Phase 573 Summary: `harness` Mono vs. Decomposed Bake-Off, Challenger Bases & Embedder Wire-Up

## Completed Work

1. **573-01 (`HARN-04` — `Qwen/Qwen3-Embedding-0.6B` `/v1/embeddings` & Tool Retrieval):**
   - Mounted OpenAI-compatible `POST /v1/embeddings` in `vox mens serve` (`crates/vox-ml-cli/src/commands/ai/serve/{schema,handlers,mod}.rs`), resolving `hub.embedder` (`Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3`) from `mens/config/domain-profiles.yaml`.
   - Added `ToolRetriever` in `crates/vox-search/src/tool_retrieval.rs` routing exclusively through `vox_actor_runtime::llm::llm_embed` (zero `candle-*` edge in `vox-search`, `vox-arch-check` exit `0`), passing `>= 0.85` top-5 recall over `mens/data/agent_episodes/tool-catalog.v1.json` (`vox-search` `288 passed`, `vox-ml-cli --features gpu` `commands::ai::serve` `56 passed`).

2. **573-02 (`HARN-01` — `Qwen3.5-4B` Mono vs. Decomposed Bake-Off):**
   - Decisively settled topology on live 72-episode `agent_episodes`:
     - Unadapted `Qwen/Qwen3.5-4B`: **54/72 (75.0%)**
     - Mono `v97-harness-mono-4b` (v1, no refusal): **54/72 (75.0%)** (`+25.0 pp` `recovers_from_error`, `+8.3 pp` `stops_when_done`, `-25.0 pp` `refuses_out_of_scope`)
     - Decomposed `v97-argument-generation-4b`: **44/72 (61.1%, -13.9 pp)** — retired
     - Decomposed `v97-tool-selection-4b`: **28/72 (38.9%, -36.1 pp)** — retired
   - Added 8-suite-decontaminated `out_of_scope_refusal` slice (`490` rows / `14%`) to `harness_union.rs`; mono v2 (`v97-harness-mono-v2-4b`) rose to **55/72 (76.4%, +1.4 pp over base)** with `+16.7 pp` `recovers_from_error`, `+16.7 pp` `refuses_out_of_scope`, and full `3×128` collateral lift on `gsm8k_think` (`71.9% -> 81.3%`) & `math500_think` (`33.6% -> 36.7%`).

3. **573-03 (`HARN-02` — Challenger Bases & Blocking Gate Integrity):**
   - `microsoft/FrogNano-4B-2609` mono v2: `55/72 (76.4%) -> 52/72 (72.2%, -4.2 pp)` — blocked by gate.
   - `Qwen/Qwen3.5-9B` mono v2: `61/72 (84.7%) -> 57/72 (79.2%, -5.5 pp)` — blocked by gate.
   - `XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B`: disqualified at unadapted baseline (`26/72`, `36.1%`, `-48.6 pp` behind `Qwen3.5-9B`).
   - Blocking `eval-gate` on `v97-harness-mono-v2-4b` passed 8-suite decontamination and `supervised_ratio` (`2.2% >= 1.5%`) and honestly blocked promotion on McNemar significance (`gains=8, losses=7, p=0.50 >= 0.05`).

4. **573-04 (`HARN-03` — Topology Retirement & Bakeoff Report):**
   - Retired decomposed `tool-selection` and `argument-generation` to `mode: retrieval_only` in `mens/config/domain-profiles.yaml` and promoted mono `harness` as the sole active agentic profile.
   - Published full evidence table in `contracts/reports/mens-v97-harness-bakeoff.json`.
