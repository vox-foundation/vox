# Phase 671 Summary

**Status:** Complete (2026-12-16/17). Requirements: CORP-01, CORP-03, CORP-04, CORP-05, CORP-06.

## Delivered
- `crates/vox-corpus/src/corpus/v7/decontaminate.rs`: 4-layer `HeldoutFirewall::filter_rows_four_layer` (13-gram, `.vox`/Rust Type-2 AST clone, `/recipes` route collision, dense cosine >= 0.80 reject, 0.75..0.80 quarantine), `REL_V118_POWERED_SUITES`, `load_all_spoke_suites_v118`, `verify_v118_powered_digests`.
- `crates/vox-corpus/src/corpus/v118_powered_suites.rs` + `mens/data/v118_powered/*.v1.jsonl` (11 suites: 5x108 primary, 5x36 sealed, 48 humaneval_vox_control) + `contracts/eval/heldout-digests.v2.json` + `contracts/mens/frozen-baselines/README.md`. v1 digests untouched.
- `corpus_readiness.rs`: `canonical_vuv_v2_primitives()` (scroll_area), React/JSX ban, permissive-license guard.
- `vox-ml-cli corpus build-spoke-dataset` (70/20/10, `--max-anchor-ratio 0.35`, Hammer/CIPR masking, VUV gapfill); `RECIPE.md` deprecated.

## Fixes outside initial scope
- `mens/config/mix-oratio.yaml`, `mix-vox-arch.yaml` (Phase 670 leftovers): non-empty, non-heldout sources.
- `extract_rs.rs`: excluded synthetic/heldout fixture modules from Rust extraction.
