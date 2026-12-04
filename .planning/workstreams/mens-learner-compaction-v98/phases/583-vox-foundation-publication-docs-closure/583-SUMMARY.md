---
phase: 583-vox-foundation-publication-docs-closure
plan: 01
milestone: v9.8
workstream: mens-learner-compaction-v98
requirements: [HUB-02]
status: complete
date: 2026-12-03
---

# Phase 583 Summary — `vox-foundation` Publication, Docs Parity & Closure

## What Was Built
- **Non-Root Spoke Gate Verification & Canonical `harness` Policy (`HUB-02`):**
  - Updated `mens/config/domain-profiles.yaml` (`harness.eval_gate: mens/config/eval-gates-harness-v98.yaml`) and `crates/vox-ml-cli/src/commands/mens/eval_gate/run_gate.rs` (`TRAINED_SPOKE_POLICIES` `"harness"` mapping).
  - Added `verify_non_root_spoke_publish_gates` in `crates/vox-populi/src/mens/hub_sync.rs` and wired `stage_non_root_spoke_bundle` to validate `gate_receipt.<spoke>.json` against its spoke policy (retaining `verify_publish_gates` fallback only for `NotRun` legacy fixture runs).
- **Gate-Passed Spoke Auto-Publish & `100% in_sync` under `vox-foundation/*` (`HUB-02`):**
  - `VOX_MENS_HF_NAMESPACE=vox-foundation target/debug/vox-ml-cli mens eval-gate --run-dir mens/runs/v98-harness-4b --policy mens/config/eval-gates-harness-v98.yaml` passed all `8` blocking gates and auto-published `23` files under `spokes/harness/` to `vox-foundation/vox-mens-qwen3.5-4b` as tag `spoke-harness-v1` (commit `0335655c12591ec8de9fadb125674040ad43363f`), while refreshing `vox-foundation/vox-mens-index` and `vox-foundation/vox-mens-playground`.
  - Gate-failing adapters (`v98-rust-4b-v2`, `v98-rust-9b-v2`, `v98-harness-4b-v2`) were not published.
  - Pulled `0.8B`, `2B`, `4B` ladder snapshots and pushed refreshed model cards/manifests in place (`7689d0400c8900333f2bba1f6f2e07779e7c1824` for `0.8B`, `65afaedd771212213b6939b5806bcf08f5f60ccd` for `2B`, `1fe135d9a29bcce9539d4ab2b6f1f40750527ed7` for `4B`), reaching `5/5` (`100%`) `in_sync` across `vox-foundation/vox-mens-qwen3.5-{0.8b,2b,4b,9b}` and `vox-foundation/vox-mens-qwen3.8-27b`.
- **v9.8 Architecture & Research Documentation:**
  - Authored `docs/src/architecture/mens-v98-learner-compaction-and-spokes-research-2026.md` with governance YAML frontmatter and `<!-- kb:summary -->` metadata, passing `vox-doc-pipeline --lint-only`.
