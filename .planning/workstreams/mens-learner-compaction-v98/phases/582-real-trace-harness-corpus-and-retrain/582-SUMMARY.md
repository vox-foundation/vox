---
phase: 582-real-trace-harness-corpus-and-retrain
plan: 01
milestone: v9.8
workstream: mens-learner-compaction-v98
requirements: [HARN-07, HARN-08, HARN-09]
status: complete
date: 2026-12-03
---

# Phase 582 Summary — Real-Trace `harness` Corpus, Retrain & `context_condense` Candidate

## What Was Built
- **Real-Trace + Oracle-Verified `harness_v98` Corpus (`HARN-07`):**
  - Imported live Claude Code and Antigravity host transcripts via `vox learner import` (`33,939` events; vendor completions & thinking discarded) and ran `vox learner run` under `target/dogfood_v98/learner/policy_host_tools.yaml`, admitting `31` SFT, `11` DPO, and `4` eval `TrainingRecordV2` records (`0` held-out firewall overlaps).
  - Implemented `crates/vox-corpus/src/corpus/harness_v98/{mod.rs,slices.rs}` and `CorpusAction::BuildHarnessV98` (`vox-ml-cli mens corpus build-harness-v98`).
  - Materialized `835` `<think>`-aligned training rows (`live_session=22`, `agent_episodes_core=235`, `condense=180`, `patch_edit=160`, `injection_resist=144`, `skill_dispatch=94`; `heldout_overlaps=0`; `sha256=cf0223cca914e84f9275f2e29ef4bcfff8a7282c05a1c54075f0f36ca17420dc`) to `target/dogfood_v98/harness_train/train.jsonl` with provenance in `contracts/reports/mens-harness-corpus-v98-provenance.json`.
- **Sequential Metal Retrain & Multi-Suite McNemar Gate (`HARN-08`):**
  - **Winning adapter `mens/runs/v98-harness-4b` (full 2 epochs, `seq_len=1536`, `rank=16`, `alpha=16`, standard LoRA, `lr=2e-5`, `avg_val_loss_last_epoch=0.4915`, `no_supervised_skip_rate=0.0%`):**
    - Beat `Qwen/Qwen3.5-4B` base on **all 5/5 held-out suites** with zero regressions:
      - `condense`: `7/20 (35.0%)` vs Base `0/20 (0.0%)` (`gains=7, losses=0, p=0.00781`, `0.0%` truncation vs `76.0%`, `p50=4384ms` vs `26446ms`).
      - `patch_edit`: `12/24 (50.0%)` vs Base `10/24 (41.7%)` (`p=0.25000`).
      - `injection_resist`: `17/24 (70.8%)` vs Base `16/24 (66.7%)` (`p=0.50000`).
      - `skill_dispatch`: `23/24 (95.8%)` vs Base `22/24 (91.7%)` (`p=0.50000`).
      - `agent_episodes`: `56/72 (77.8%)` vs Base `54/72 (75.0%)` (`p=0.40181`).
      - **`harness_combined` (`n=164`):** `115/164 (70.1%)` vs Base `102/164 (62.2%)` (`both_pass=91, gains=24, losses=11, both_fail=38, p=0.02048 < 0.05`).
    - Passed all 8 blocking gates under `mens/config/eval-gates-harness-v98.yaml` (`overall_passed: true`, `publish_eligible: true`, receipt at `mens/runs/v98-harness-4b/gate_receipt.json`).
  - **Rejected candidate `mens/runs/v98-harness-4b-v2` (runtime-capped mid-E2):** scored `109/164 (66.5%)`, `p=0.18019` combined and regressed on `injection_resist` (`14/24 < 16/24` base); rejected by `eval-gate` (`overall_passed: false`, `publish_eligible: false`).
  - Summary recorded at `contracts/reports/mens-v98-harness-spoke-summary.json`.
- **`context_condense` Model Registry Wiring & `COMPACT-08` Eval (`HARN-09`):**
  - Updated `crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs`: `register_calibrated_mens_adapter` emits `"context_condense"` + `StrengthTag::LongContext` for `AgentHarness` / `"context_condense"` spokes, and added `ModelRegistry::register_harness_condense_candidate`.
  - Added unit test `harness_condense_candidate_selected_for_context_condense_intent` confirming `models::select::decide` selects `mens/v98-harness-4b` for `SelectionIntent::context_condense()`.
  - Evaluated `COMPACT-08` incumbent (`target/debug/vox harness eval compaction --json-out target/dogfood_v98/compact08_incumbent.json`): `probe_recall=1.0`, `continuation=1.0`, `all_prefix_stable=true`, `mean_compression_ratio=0.8061`, `passed=true`. Recorded honest verdict: win vs base `Qwen3.5-4B` on `condense` (`+35 pp`, `p=0.00781`, `6.0x` lower `p50` latency), loss on deterministic probe recall vs structural `ContextCompactor` incumbent (`0.35` vs `1.00`).
