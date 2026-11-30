# Phase 566 Plan: Verified Intelligence Gap-Fill, `<think> -> .vox` Bridge, `W-BFD` Packing & `dogfood_v7` Build

**Milestone:** `v9.6` (`mens-corpus-intelligence-balance-v96`)
**Requirements:** `GAP-01..04`, `PACK-01..02`
**Execution Mode:** Wave 1C (`W-BFD` packer in parallel with Wave 1A/1B) followed by Wave 2 (`distill-gaps` + `build-v7` under `CARGO_TARGET_DIR=target/v96_corpus_tools`).

## Tasks

1. **[PARALLEL-SAFE — Wave 1C]** Upgrade sequence packing in `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/` from online Next-Fit to Epoch-Windowed Best-Fit Decreasing (`W-BFD`, `W = 64` + bin shuffle) with unit tests for doc isolation, packing gain, and zero `<think>` ordering bias.
2. **[SEQUENTIAL — Wave 2, after Wave 1A + 1B]** Implement `crates/vox-ml-cli/src/commands/corpus/{distill_gaps,gapfill_seeds,build_v7}.rs` (routed strictly via `vox_actor_runtime::llm` + Clavis, MIT/Apache-2.0 allowlist, 100% `harness_oracle` + `wrong_stub` verified), synthesize distinct gap-fill + `<think> -> .vox` bridge + real `vox check` `error_correction` rows, assemble `target/dogfood_v7/train.jsonl` (`2,000–2,400` rows) + `mens/config/mix.yaml` sync, and write `contracts/reports/mens-corpus-v7-provenance.json`.
