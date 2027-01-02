---
phase: 782
slug: canonical-wasm-compute
workstream: sovereign-browser-turso-v140
milestone: v14.0
status: passed
---

# Phase 782 Context — Canonical WASM Compute Plane (`@place(compute)`)

## Goal

Add `PlacementHint::Compute` (`@place(compute)`) with `vox/placement/unsat` rejection for native capabilities or `@reactive`, ship the standalone `wasm-compute/` Rust `cdylib` + `vox-wasm-compute.ts` pre-mount loader emitter, and verify bit-identical differential equivalence including lossless `i64 > 2^53`.

## Requirements Covered

- `P782-01`: Add `PlacementHint::Compute` in `vox-ast`, parse `@place(compute)`, map to `Placement::Shared` compatibility in `placement.rs`, reject native capabilities / `@reactive` with `PLACEMENT_UNSAT`.
- `P782-02`: Ship `crates/vox-codegen/src/wasm_compute/mod.rs` emitting standalone `wasm-compute/` Rust `cdylib` (`wasm32-unknown-unknown`) + `vox-wasm-compute.ts` pre-mount loader.
- `P782-03`: Pass `crates/vox-codegen/tests/wasm_compute_differential_test.rs` (`i64 > 2^53`, `Decimal`, nested ADT `match`, BLAKE3/SHA-3, fixed-nonce vectors, randomized `OsRng`-nonce AEAD round-trip & tamper rejection).
- `P782-04`: Adjacent unit tests for every new `pub fn` in `wasm_compute` and `placement.rs`.
