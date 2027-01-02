---
phase: "786"
audited: "2027-01-02T14:04:00Z"
status: passed
threats_open: 0
threats_mitigated: 7
scope: sovereign-browser-turso-v140
---

# Phase 786 Security Gate (`v14.0` — `sovereign-browser-turso-v140`)

**Result:** `PASS` (`threats_open: 0`, `7 / 7` security boundaries audited and verified post-review).

## Threat & Boundary Matrix

| ID | Security Boundary | Threat | Mitigation & Verification | Status |
| :--- | :--- | :--- | :--- | :---: |
| **T-01** | Python AI 2-Lane Sidecars (`contracts/python/sidecars/*.vox.pyi`) | Arbitrary code execution via `pickle` or unsafe `torch.load` | `pickle`/`torch.load`/`eval`/`exec` permanently denied; `load_safetensors`/`load_onnx` require `@uses(python, fs)`. Verified across all 12 sidecars (`0` matches). | `CLOSED` |
| **T-02** | Application Cryptography (`crates/vox-codegen/src/wasm_compute/mod.rs`) | Direct banned crypto crate imports bypassing `vox-crypto` | `wasm_compute` delegates strictly to `vox_crypto::facades::{secure_hash, compliance_hash}`; `str`-typed crypto calls rejected cleanly until byte-slice ABI marshaling is wired (`CR-03`). Pre-existing `sha3` imports in unrelated `syntax_k.rs:20`/`hir_export/lower.rs:5` tracked as `IN-09`. | `CLOSED` |
| **T-03** | Zero-`any` TypeScript Interop (`vox_signals_emit.rs`, `type_importer.rs`, `.vox.pyi`) | Unchecked `any`/`unknown` leakage or UTF-8 slicing panic on untrusted `.d.ts` | Zero `any`/`unknown` in `vox-signals.ts`, all `.vox.pyi` sidecars, and utility wrappers; `contains_explicit_any_or_unknown_token` switched to byte-slice prefix checks (`WR-06`); empty `Pick`/`Omit` selectors fail explicitly (`WR-07`). | `CLOSED` |
| **T-04** | SVG Output & File Reads (`crates/vox-compiler/src/eval/plot_plan.rs`) | Stored XSS via unescaped SVG text or DoS via unbounded CSV/FIFO reads | `xml_escape` escapes `& < > " '` across `title`, `source`, `x_col`, `y_col`; `chart_kind` allowlisted; `extract_csv_series` verifies `metadata().is_file()` and caps reads at `16 MiB` (`WR-13`). | `CLOSED` |
| **T-05** | WASM Linear Memory (`crates/vox-codegen/src/wasm_compute/mod.rs`) | Null-pointer write, OOB view, leaked `Decimal` input buffers, unaligned `dealloc`, `getRandomValues` quota failure | `__vox_wasm_pack_utf8` checks `len <= u32::MAX` & `!ptr.is_null()` (`CR-01`); `__vox_wasm_unpack_decimal` validates alignment/overflow and frees input buffer via `vox_wasm_dealloc` (`CR-02`); TS alloc/view helpers check null, 8-byte alignment, and bounds (`WR-01`/`WR-02`); `fill_random_bytes` captures `memory` pre-assignment and chunks at 64 KiB (`WR-03`). | `CLOSED` |
| **T-06** | Browser TursoDB Persistence & Isolation (`crates/vox-codegen/src/turso_web/mod.rs`) | Cross-tab lost updates, Spectre/COOP misconfiguration, unserialized transactions, partial rollback masking | `COOP: same-origin` + `COEP: require-corp` emitted only for `LocalFirst`; FIFO `leaseQueue` + required `navigator.locks.request`; Tier-B atomic two-slot IDB resolves strictly on `tx.oncomplete` and reconciles newer cross-tab snapshots inside the lease (`CR-05`); guarded `ROLLBACK`, `close` idempotency, ephemeral `initPromise` dedup, and worker error rejection (`WR-09`/`WR-10`); `serde_json::to_string` JS escaping (`IN-01`). | `CLOSED` |
| **T-07** | Secrets & Env Hygiene (`vox ci secret-env-guard`) | Hardcoded credentials or direct secret env var reads bypassing Clavis | `vox ci secret-env-guard` passes cleanly (`0` findings); focus files reference only non-secret config flags (`VOX_WEB_EMIT_SCAFFOLD`, `VOX_DB_MVCC`) and runtime-supplied `authToken`. | `CLOSED` |
