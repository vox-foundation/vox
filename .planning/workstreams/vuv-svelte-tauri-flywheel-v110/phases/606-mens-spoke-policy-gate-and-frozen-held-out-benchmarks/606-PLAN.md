# Phase 606 Plan: MENS Spoke Policy Gate & Frozen Held-Out Benchmarks

## Wave 1: `SPOKE-01` — `vox ci spoke-policy-guard`
- [ ] Add `crates/vox-populi/src/mens/tensor/spoke_policy_guard.rs` (`#[cfg(feature = "mens")] pub mod spoke_policy_guard;` in `crates/vox-populi/src/mens/tensor/mod.rs`).
- [ ] Parse `contracts/mens/spoke-scope-policy.v1.yaml`, verify schema/forbidden-spoke/path invariants, and validate `domain-profiles.yaml`, `training-presets.v1.yaml`, `mens/config/mix-*.yaml`, `mens/config/hub-cards.yaml`, and corpus extractor spoke identifiers.
- [ ] Add unit tests proving shipped repo passes and injecting each of the 8 forbidden spokes (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`) across profiles/presets/mixes/hub-cards/extractors fails deterministically.
- [ ] Wire `vox ci spoke-policy-guard` (`CiCmd::SpokePolicyGuard`, `run_spoke_policy_guard`, `pre_push.rs`, `catalog.v1.yaml`, `policy-registry.v1.yaml`, `check-targets.v1.yaml`, `command_catalog_paths_baseline.txt`, `operations-sync --target all --write`).

## Wave 2: `SPOKE-02` — Oracle-Verified & Frozen Held-Out Suites
- [ ] Create `crates/vox-corpus/src/corpus/v11_heldout_suites.rs` (no `.py`/`.sh` glue per `AGENTS.md`) to materialize & oracle-verify `64` items each for:
  - `mens/data/vuv_v2_bench/items.v1.jsonl`
  - `mens/data/vox_arch_rust_bench/items.v1.jsonl`
  - `mens/data/polyglot_ui_interop_bench/items.v1.jsonl`
- [ ] Register all 3 suites in `crates/vox-corpus/src/corpus/v7/decontaminate.rs` (`REL_SPOKE_HELDOUT_SUITES`, `load_all_spoke_suites`) with `count >= 60` and `training_eligible == false` enforcement.
- [ ] Record exact `xxh3_128:<hex>` digests in `contracts/eval/heldout-digests.v1.json` and run oracle + firewall verification (`cargo test -p vox-corpus --lib decontaminate`, `cargo test -p vox-corpus --lib v11_heldout_suites`).

## Wave 3: Phase 606 Seal
- [ ] Confirm `vox ci spoke-policy-guard` passes cleanly and `vox-arch-check` introduces zero new errors.
- [ ] Write `606-SUMMARY.md` + `606-VERIFICATION.md` and update `REQUIREMENTS.md` (`SPOKE-01`, `SPOKE-02`), `ROADMAP.md`, and `STATE.md`.
