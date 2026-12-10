# Phase 601 Verification — `FMWK-01..05`

**Verified:** 2026-12-07
**Status:** PASSED (Real Compiler + Codegen + Contract Execution)

| Req | Check Description | Observed Command Output | Status |
|---|---|---|---|
| `FMWK-01`, `FMWK-02` | Route search schema, unknown route, and loader -> component `data` prop typechecking | `cargo test -p vox-compiler --test framework_upgrades_test` -> `2 passed; 0 failed` | PASS |
| `FMWK-01`, `FMWK-02` | `routes.manifest.ts` emits `validateSearch`, `loaderDeps`, `pendingComponent`, `errorComponent`, and combined search+params `loader` | `cargo test -p vox-codegen --test framework_upgrades_codegen_test` (`fmwk_01_02_...`) -> `passed` | PASS |
| `FMWK-03`, `FMWK-04`, `FMWK-05` | `invalidates` query resolution, `@live` `Stream[T]`, and `@cache` unvaried auth purity rejection (`vox/cache/impure-unvaried-context`) | `cargo test -p vox-compiler --test framework_upgrades_test` (`fmwk_03_04_05_...`) -> `passed` | PASS |
| `FMWK-03`, `FMWK-04`, `FMWK-05` | `vox-client.ts` emits `invalidateQueries`, `invalidateTag`, `subscribe_*` via `EventSource` (no `setInterval`, no `StreamSchema`) & `AppContractModule` carries `is_live` / `cache_policy` / `invalidates` | `cargo test -p vox-codegen --test framework_upgrades_codegen_test` (`fmwk_03_04_05_...`) -> `passed` | PASS |
| Regression & Hygiene Guard | Diagnostic code uniqueness, ContractIR characterization, Codegen unit/integration suites, RN parity, architecture layers | `audit_rule_collision`: `1 passed`; `app_contract`: `4 passed`; `vox-codegen --lib`: `471 passed`; `vox-codegen --test it`: `51 passed`; `vox-rn-codegen`: `55 passed`; `vox-arch-check`: `0` new errors | PASS |
