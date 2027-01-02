---
phase: "786"
reviewed: "2027-01-02T14:02:07Z"
depth: standard
files_reviewed: 29
files_reviewed_list:
  - crates/vox-cli/src/commands/build.rs
  - crates/vox-cli/src/commands/run.rs
  - crates/vox-cli/src/commands/l10n.rs
  - crates/vox-cli/src/l10n_engine/delta.rs
  - crates/vox-foundation/src/l10n/catalog.rs
  - crates/vox-publisher/src/scientia_evidence/worthiness.rs
  - crates/vox-cli-research/src/pipeline.rs
  - crates/vox-codegen-ts/src/vox_signals_emit.rs
  - crates/vox-codegen/src/type_importer.rs
  - crates/vox-codegen/src/web_ir/validate_extern_box.rs
  - crates/vox-codegen/src/wasm_compute/mod.rs
  - crates/vox-codegen/src/turso_web/mod.rs
  - crates/vox-compiler/src/eval/plot_plan.rs
  - contracts/python/sidecars/numpy.vox.pyi
  - contracts/python/sidecars/onnxruntime.vox.pyi
  - contracts/python/sidecars/polars.vox.pyi
  - contracts/python/sidecars/safetensors.torch.vox.pyi
  - contracts/python/sidecars/sentence_transformers.vox.pyi
  - contracts/python/sidecars/tokenizers.vox.pyi
  - contracts/python/sidecars/transformers.vox.pyi
  - contracts/mens/spoke-scope-policy.v1.yaml
  - docs/src/architecture/layers.toml
  - docs/src/architecture/svelte5-tauri2-fullstack-codegen-research-2026.md
  - docs/src/architecture/vox-token-efficiency-and-syntax-k-research-2026.md
  - docs/src/architecture/mens-spoke-training-boundary-ssot-2026.md
  - crates/vox-codegen/src/v14_benchmarks.rs
  - contracts/reports/v14-sovereign-web-benchmarks.v1.json
  - crates/vox-db/src/store/open.rs
  - crates/vox-db/tests/no_last_insert_rowid_contract.rs
findings:
  critical: 5
  warning: 14
  info: 9
  total: 28
status: issues_found
---

# Phase 786 Code Review (`v14.0` — `sovereign-browser-turso-v140`)

Fresh-context read-only `code-reviewer` subagent (`depth: standard`) audited 29 files across `v14.0` Path A Lean runtime emitters, compiler guards, sidecars, contracts, docs, and the 4 pre-existing warning fixes.

## Critical Findings (`5`)

- **CR-01** (`crates/vox-codegen/src/wasm_compute/mod.rs:274-283`): `__vox_wasm_pack_utf8` copied into `vox_wasm_alloc` output without null-check or `u32::MAX` length guard.
- **CR-02** (`crates/vox-codegen/src/wasm_compute/mod.rs:288-298`, `868-871`): `__vox_wasm_unpack_decimal` lacked alignment/overflow bounds validation and leaked every input `Decimal` string buffer (never called `vox_wasm_dealloc`).
- **CR-03** (`crates/vox-codegen/src/wasm_compute/mod.rs:177-190`, `257-263`, `618-650`): `crypto.hash_secure` / `compliance_hash` lowered packed `i64` `str` handles directly into `&[u8]` helpers, producing guaranteed compile errors in generated `wasm-compute/src/lib.rs`.
- **CR-04** (`crates/vox-codegen-ts/src/vox_signals_emit.rs:97-107`, `226-237`): `createVoxComputed` executed listeners eagerly on asymmetric diamond graphs (`A -> B -> C`, `A -> C`), emitting glitched intermediate values when `C` subscribed to `A` before `B`.
- **CR-05** (`crates/vox-codegen/src/turso_web/mod.rs:394`, `487-534`): Tier-B `idb-snapshot` mode kept `snapshotGeneration` only in worker memory and never reloaded newer cross-tab snapshots under `navigator.locks`, risking silent lost updates.

## Warning Findings (`14`)

- **WR-01** (`crates/vox-codegen/src/wasm_compute/mod.rs:852-857`, `900-919`): Missing `ptr === 0` checks in TS WASM allocation helpers (`encodeUtf8ToWasm`, `writeInt64Slice`, `writeFloat64Slice`).
- **WR-02** (`crates/vox-codegen/src/wasm_compute/mod.rs:318-327`, `886-895`): Missing 8-byte alignment check in `vox_wasm_dealloc` and alignment/bounds checks in `viewInt64Buffer`/`viewFloat64Buffer`.
- **WR-03** (`crates/vox-codegen/src/wasm_compute/mod.rs:815-818`): `fill_random_bytes` called `requireWasmExports()` during instantiate and did not chunk `> 65,536`-byte `getRandomValues` requests.
- **WR-04** (`crates/vox-codegen/src/wasm_compute/mod.rs:100`): Hardcoded `vox-crypto = { path = "../crates/vox-crypto" }` assumption lacks workspace-layout note.
- **WR-05** (`crates/vox-codegen-ts/src/vox_signals_emit.rs:394-397`): `useVoxComputed`'s `getSnapshot` mutated `trackedDeps`/subscriptions during render and invalidated `useCallback` on inline arrows.
- **WR-06** (`crates/vox-codegen/src/type_importer.rs:1136-1168`): `contains_explicit_any_or_unknown_token` sliced `src[i..]` byte-by-byte, risking UTF-8 char-boundary panic on non-ASCII `.d.ts` input.
- **WR-07** (`crates/vox-codegen/src/type_importer.rs:1375`, `1850-1853`): `try_resolve_object_type_expr` treated empty `Pick`/`Omit` keys (unresolved `keyof T`) as keeping all fields instead of failing explicitly.
- **WR-08** (`crates/vox-codegen/src/web_ir/validate_extern_box.rs:54-62`, `194`, `296`): `extract_meta_from_pairs` treated any attribute value containing substring `"@vuv_audited"` as audited and propagated `ancestor_audited` to unrelated descendants.
- **WR-09** (`crates/vox-codegen/src/turso_web/mod.rs:621`, `642-654`, `764`): Unguarded `await db.exec("ROLLBACK")` masked `txErr`; concurrent `close` calls in `local-first` could double-close.
- **WR-10** (`crates/vox-codegen/src/turso_web/mod.rs:727-736`, `893-907`): Ephemeral `ensureMemoryDb()` lacked `initPromise` dedup; `TursoWebClient` lacked `onerror`/`onmessageerror` and pending-map rejection on `close()`.
- **WR-11** (`crates/vox-cli/src/commands/build.rs:661-705` vs `crates/vox-cli-research/src/pipeline.rs:845-863`): Divergent `Vox.toml` topology parsing (`build.rs` hand-parsed lines and accepted `local_first`; `pipeline.rs` used `toml::from_str` and omitted `local_first`).
- **WR-12** (`crates/vox-cli/src/commands/build.rs:456-480`, `514-530`): `wasm_artifacts`/`turso_artifacts` were written before `codegen_rust::generate` succeeded, and stale `src/turso-worker.ts`/`public/_headers` were not cleaned up when switching to `client-server`.
- **WR-13** (`crates/vox-compiler/src/eval/plot_plan.rs:251-252`): `extract_csv_series` read CSV files unbounded without regular-file metadata check.
- **WR-14** (`crates/vox-codegen/src/v14_benchmarks.rs:171-172`, `772`, `1076`, `1149`): Predictable PID temp dir instead of `tempfile::tempdir()`; `emitted_wasm_bundle_bytes` alias needed explicit doc clarity; inline topology check mirror needed explicit comment.

## Info Findings (`9`)

- **IN-01** (`turso_web/mod.rs:992`): Use `serde_json::to_string` instead of `{route_path:?}` for JS string escaping (fixed alongside WR-09/10).
- **IN-02** (`run.rs:344-366`): Verify `dist/` vs `dist/app` Vite root copy for `BuildTarget::Web`.
- **IN-03** (`l10n.rs:425`): Token estimate uses `target_locales.first()` prompt across locales.
- **IN-04** (`pipeline.rs:855-919`): Extend `collect_browser_topology_diagnostics` to `hir.endpoint_fns` if host caps appear there.
- **IN-05** (`spoke-scope-policy.v1.yaml:24` vs `mens-spoke-training-boundary-ssot-2026.md:67-70`): Minor `vox-lang`/`vox_lang` spelling difference.
- **IN-06** (`vox-token-efficiency-and-syntax-k-research-2026.md:17`): Mention candid `aggregate_emitted_savings_pct: -1300.16` alongside `68.02%` source savings.
- **IN-07** (`svelte5-tauri2-fullstack-codegen-research-2026.md:22-152`): Body prose uses historical present tense beneath the `status: "superseded"` banner.
- **IN-08** (`no_last_insert_rowid_contract.rs:21-40`): `strip_line_comment` does not handle raw strings/block comments/char literals.
- **IN-09** (out-of-scope pre-existing): `vox-codegen/src/syntax_k.rs:20` and `vox-codegen/src/hir_export/lower.rs:5` contain pre-existing `use sha3::{Digest, Sha3_256};` imports (track for `vox-crypto` migration).
