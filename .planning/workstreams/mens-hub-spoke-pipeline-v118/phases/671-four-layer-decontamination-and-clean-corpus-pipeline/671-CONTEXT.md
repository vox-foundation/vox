# Phase 671 Context: 4-Layer Semantic Decontamination, Clean Corpus Rebuild & `n >= 105` Suites

**Date:** 2026-12-16
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)
**Requirements:** `CORP-01`, `CORP-03`, `CORP-04`, `CORP-05`, `CORP-06`

## Decisions & Ground-Truth Corrections
1. **Preserve frozen `v1` held-out baselines:** `REL_HELDOUT_SUITES`, `REL_SPOKE_HELDOUT_SUITES`, `mens/data/*/items.v1.jsonl`, and `contracts/eval/heldout-digests.v1.json` are immutable (`all_three_v11_heldout_suites_pass_oracle_and_match_frozen_disk_bytes_readonly` and `frozen_heldout_digests_match_committed_manifest` remain 100% green). New statistically powered `v11.8` suites (`n >= 105` primary + disjoint `>= 36` sealed confirmation + `humaneval_vox_control`) live additively under `mens/data/v118_powered/` and `contracts/eval/heldout-digests.v2.json`.
2. **Real VUV v2 Primitive Set (`primitives/mod.rs`):** `scroll_region` is an invalid hallucinated tag; the canonical tag in `crates/vox-codegen/src/web_ir/primitives/mod.rs` is **`scroll_area`**. All React/JSX idioms (`import react.`, `use_state`, `useState(`, `className=`, `raw_class=`, `onClick=`, `onChange=`, `onSubmit=`, `<div `, `<span `, `<button `) and hallucinated VUV tags (`scroll_region`, `list_view`, `tree_view`) are hard-rejected from `spoke:vox-lang` training data.
3. **Hermetic 4-Layer Firewall (`decontaminate.rs`):** Keep `vox-corpus` network-free and L3-compliant: implement Layer-1 (5/8/13-gram 50%-span), Layer-2 (Vox `VoxDualStream` + Rust `syn::File` Type-2 AST clone + route path collision e.g. `/recipes`), Layer-3 (dense embedding `SemanticEmbedder` trait with built-in deterministic hashed TF-IDF embedder + pluggable precomputed dense vectors at $\tau \ge 0.80$), and Layer-4 (borderline $0.75 \le \text{score} < 0.80$ conservative quarantine) **before** train/val split.
4. **Preventing Anchor Collapse & Interface Overfitting:** `build-spoke-dataset` enforces `--max-anchor-ratio 0.35`, `70/20/10` core/repair/refusal target mixing, permissive license filtering, and deterministic Hammer 2.1 / CIPR function/parameter masking for `harness` data.
5. **`RECIPE.md` Deprecation:** `mens/data/train/v11_vox_lang/RECIPE.md` is explicitly marked deprecated in favor of `vox-ml-cli corpus build-spoke-dataset`.
