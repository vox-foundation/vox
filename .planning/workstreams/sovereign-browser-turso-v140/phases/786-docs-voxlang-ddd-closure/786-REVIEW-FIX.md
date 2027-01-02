---
phase: "786"
fixed_at: "2027-01-02T14:07:00Z"
status: all_fixed
fix_scope: critical_warning
findings_in_scope: 19
fixed: 19
skipped: 0
iteration: 1
info_also_fixed:
  - IN-01
  - IN-06
---

# Phase 786 Code Review Fix Log (`v14.0` — `sovereign-browser-turso-v140`)

All **19 / 19** in-scope findings (`CR-01..05` and `WR-01..14`) plus `IN-01` and `IN-06` were fixed cleanly, formatted with `rustfmt --edition 2024`, and verified against targeted crate test suites with zero regressions.

## Fixed Findings

- **CR-01** (`wasm_compute/mod.rs`): Added `u32::MAX` length check and `!ptr.is_null()` assertion in `__vox_wasm_pack_utf8` prior to `copy_nonoverlapping`.
- **CR-02** (`wasm_compute/mod.rs`): Added 8-byte alignment, `isize::MAX`, and `checked_add` bounds assertions plus `vox_wasm_dealloc` cleanup inside `__vox_wasm_unpack_decimal` (eliminates per-call input `Decimal` leak).
- **CR-03** (`wasm_compute/mod.rs`): Rejected `str`-typed crypto calls cleanly (`return None` -> `E-WASM-COMPUTE-UNSUPPORTED`) until packed `i64` byte-slice ABI marshaling is wired.
- **CR-04** (`vox_signals_emit.rs`): Replaced eager listener execution with a `WeakMap`-backed two-phase push-pull state machine (`CLEAN`/`MAYBE_DIRTY`/`DIRTY`) for diamond glitch-free `createVoxComputed`.
- **CR-05** (`turso_web/mod.rs`): Added `reconcileTierBSnapshotIfStale(db)` inside `withShortTransactionLease` so tabs pull newer cross-tab IndexedDB snapshots before reads/writes/close.
- **WR-01** (`wasm_compute/mod.rs`): Added `byteLen > 0 && ptr === 0` guards in `encodeUtf8ToWasm`, `writeInt64Slice`, and `writeFloat64Slice`.
- **WR-02** (`wasm_compute/mod.rs`): Added 8-byte alignment check in `vox_wasm_dealloc` and alignment/bounds checks in `viewInt64Buffer`/`viewFloat64Buffer`.
- **WR-03** (`wasm_compute/mod.rs`): Captured `activeMemory` in `initVoxWasmCompute` and chunked `crypto.getRandomValues` at `65,536` bytes.
- **WR-04** (`wasm_compute/mod.rs`): Documented `vox-crypto` workspace-layout path override in generated `wasm-compute/Cargo.toml`.
- **WR-05** (`vox_signals_emit.rs`): Made `useVoxComputed`'s `getSnapshot` side-effect-free via `useState(() => createComputedHookStore(compute))` backed by `createVoxComputed`.
- **WR-06** (`type_importer.rs`): Replaced `src[i..]` slicing with byte-slice prefix checks (`bytes[i..].starts_with(kw_bytes)`) in `contains_explicit_any_or_unknown_token`.
- **WR-07** (`type_importer.rs`): Emitted explicit `vox/import-types/unresolved-key-selector` error when `Pick`/`Omit` resolves zero literal keys (preserving nested `Partial`/`Omit`/`Pick` for the 20 React 19 ecosystem slices).
- **WR-08** (`validate_extern_box.rs`): Restricted audit waivers to `is_audit_key(key)` with exact matching (removed substring `"@vuv_audited"` matching and blind `ancestor_audited` propagation).
- **WR-09** (`turso_web/mod.rs`): Wrapped `db.exec("ROLLBACK")` in `try { ... } catch {}` across both workers; cleared `dbHandle`/`initPromise` before awaiting `close()` in `local-first`.
- **WR-10** (`turso_web/mod.rs`): Added `initPromise` dedup in `ensureMemoryDb()` and `worker.onerror`/`onmessageerror` + `rejectAllPending` in `TursoWebClient`.
- **WR-11** (`build.rs` & `vox-cli-research/src/pipeline.rs`): Unified both topology loaders on `toml::from_str` accepting `"local-first" | "local_first" | "ephemeral"`; surfaced read/parse errors in `build.rs`.
- **WR-12** (`build.rs`): Deferred writing `wasm_artifacts`/`turso_artifacts` until after `codegen_rust::generate` succeeds; cleaned up stale `src/turso-worker.ts`/`public/_headers` when switching to `client-server`.
- **WR-13** (`plot_plan.rs`): Added regular-file `metadata().is_file()` check and `16 MiB` bounded read (`File::take`) in `extract_csv_series`.
- **WR-14** (`v14_benchmarks.rs`): Removed PID-based `/tmp` temp dir (parsed sample TOML in-memory); documented `emitted_wasm_bundle_bytes` compatibility alias and inline topology check mirror.
- **IN-01** (`turso_web/mod.rs`): Switched `emit_client_server_rpc_client_ts` from `{route_path:?}` to `serde_json::to_string`.
- **IN-06** (`vox-token-efficiency-and-syntax-k-research-2026.md`): Added candid `-1300.16%` emitted UI token delta alongside `68.02%` source token savings.

## Remaining Non-Blocking Info Items

- `IN-02`..`IN-05`, `IN-07`..`IN-09` (recorded in `786-REVIEW.md`; `IN-09` tracks pre-existing `sha3` imports in untouched `syntax_k.rs:20` and `hir_export/lower.rs:5`).
