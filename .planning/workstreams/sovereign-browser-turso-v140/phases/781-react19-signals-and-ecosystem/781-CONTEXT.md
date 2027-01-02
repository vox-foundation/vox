---
phase: 781
slug: react19-signals-and-ecosystem
workstream: sovereign-browser-turso-v140
milestone: v14.0
status: passed
---

# Phase 781 Context — React 19 + Fine-Grained Signals, `@vuv_audited` Guards & 20-Pkg Interop

## Goal

Ship dependency-free `vox-signals.ts` for React 19 (`useSyncExternalStore`, `voxBatch`), eliminate `any` fallbacks in `type_importer.rs` React 19 utility type unwrapping, enforce `@vuv_audited` touch-target contracts on external components, and pass the 20-package React 19 ecosystem suite.

## Requirements Covered

- `P781-01`: Emit `vox-signals.ts` (`useVoxSignal`, `useVoxComputed`, `voxBatch` via React 19 `useSyncExternalStore`) from `vox-codegen-ts`.
- `P781-02`: Upgrade `vox-codegen/src/type_importer.rs` to unwrap React 19 utility types (`PropsWithChildren`, `FC`, `FunctionComponent`, `MemoExoticComponent`, `ForwardRefExoticComponent`, `Readonly`, `Partial`, `Pick`, `Omit`, `ReactNode`, `JSX.Element`, literal unions, callbacks) with zero `any` fallback.
- `P781-03`: Add `validate_extern_component_contracts` in `web_ir` supporting `@vuv_audited` / `intrinsic_min_w` / `intrinsic_min_h`.
- `P781-04`: Ship `crates/vox-codegen/tests/react19_ecosystem_interop_test.rs` passing all 20 canonical React 19 ecosystem packages end-to-end.
