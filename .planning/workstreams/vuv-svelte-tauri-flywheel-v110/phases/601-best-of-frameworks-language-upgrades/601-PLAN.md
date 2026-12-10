# Phase 601: Best-of-Frameworks Language Upgrades (`FMWK-01..05`) — Execution Plan

**Requirements:** FMWK-01, FMWK-02, FMWK-03, FMWK-04, FMWK-05

## Steps
1. **Task 601.1 (`FMWK-01`, `FMWK-02`):** Add `RouteSearchField` (`search: { ... }`) on `RouteEntry`, parse it in `tail.rs`, validate `link(to/href, search)` & `navigate(...)` + `loader -> component` `data` prop type unification in `typeck`, and emit typed search schema + auto pending/error fallback support in `route_manifest.rs`.
2. **Task 601.2 (`FMWK-03`, `FMWK-04`, `FMWK-05`):** Add `invalidates`, `optimistic_fn`, `is_live`, and `cache_policy` (`@cache(ttl, tags, vary)`, `@live`, `mutation(invalidates: [...])`) across lexer, AST, parser, HIR, `typeck` purity/`invalidate_tag` checks, `AppContractModule`/`WebIr`, and `vox_client.rs` (auto query invalidation listeners + `EventSource`/`voxChannel` live streaming).
3. **Verify & Seal:** Run RED -> GREEN `framework_upgrades_test` + codegen tests, `vox-compiler`, `vox-codegen --lib`, `vox-rn-codegen`, `vox-arch-check`, format `.rs` files, and write `601-SUMMARY.md` & `601-VERIFICATION.md`.
