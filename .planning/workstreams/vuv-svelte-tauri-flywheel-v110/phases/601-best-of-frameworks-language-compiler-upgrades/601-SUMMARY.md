# Phase 601 Summary — Best-of-Frameworks Language & Compiler Upgrades (`FMWK-01..05`)

**Milestone:** `v11.0` (`vuv-svelte-tauri-flywheel-v110`)
**Status:** Complete & Verified
**Requirements:** `FMWK-01`, `FMWK-02`, `FMWK-03`, `FMWK-04`, `FMWK-05`

## Delivered Artifacts
- **AST / Lexer / Parser / HIR (`vox-ast`, `vox-compiler`)**:
  - `crates/vox-compiler/src/lexer/token.rs`: Added `Token::AtLive` (`@live`) and `Token::AtCache` (`@cache`).
  - `crates/vox-ast/src/decl/ui.rs`: Added `RouteSearchField` and `search_params: Vec<RouteSearchField>` on `RouteEntry`.
  - `crates/vox-ast/src/decl/fundecl.rs`: Added `CachePolicySpec`, `EndpointModifiers`, and `invalidates`, `optimistic_fn`, `is_live`, `cache_policy` on `EndpointDecl`.
  - `crates/vox-compiler/src/parser/descent/{mod.rs,decl/head.rs,decl/head_fn.rs,decl/tail.rs,expr/pratt_match.rs}`: Parsed `routes { ... }` `with (loader:, search: { ... }, pending:, error:)`, `mutation(invalidates: [...])`, `@live`, `@cache(ttl:, tags:, vary:)`, and `to=` keyword arguments on `<link>` JSX elements.
  - `crates/vox-compiler/src/hir/{nodes/decl.rs,lower/mod.rs}`: Lowered `HirCachePolicy` and endpoint modifiers (`invalidates`, `optimistic_fn`, `is_live`, `cache_policy`) into `HirEndpointFn`.
- **Static Semantic Analysis (`vox-compiler/src/typeck/`)**:
  - `diagnostics.rs`: Registered `"vox/cache/impure-unvaried-context"`, `"vox/route/invalid-search-param"`, and `"vox/route/unknown-route"` in `ALL_COMPILER_DIAGNOSTIC_CODES`.
  - `builtins.rs`: Registered `invalidate_tag(tag: str) -> Unit` and `navigate(path: str[, search]) -> Unit`.
  - `env.rs` & `registration.rs`: Registered `RouteSig` entries with resolved `search_params` types.
  - `checker/mod.rs` & `checker/expr.rs`: Validated `routes` loader return vs component `data` prop type mismatch (`vox/types/type-mismatch`), `invalidates` query existence, `@live` `Stream[T]` unification, `@cache` purity with unvaried auth/header context rejection (`vox/cache/impure-unvaried-context`), and `link(to=/href=..., search=...)` / `navigate(path, search)` static route & search schema checking.
- **Contract IR, AppContract, WebIR & TypeScript Client/Router Codegen (`vox-compiler`, `vox-codegen`, `vox-codegen-ts`)**:
  - `contract_ir/{mod.rs,project.rs}` & `app_contract.rs`: Added `ContractCachePolicy` and projected `invalidates`, `optimistic_fn`, `is_live`, `cache_policy` (with `Stream[T]` projecting to wire arrays) plus optional serde-skipped fields on `AppServerFnContract` / `AppMutationContract`.
  - `crates/vox-codegen/src/web_ir/lower.rs`: Lowered `RouteEntry.search_params` into `meta["searchParams"]`.
  - `crates/vox-codegen-ts/src/route_manifest.rs`: Validated `errorComponent` and conditionally emitted `validateSearch`, `loaderDeps`, `errorComponent`, and combined params+search `loader` calls.
  - `crates/vox-codegen-ts/src/vox_client.rs`: Conditionally emitted `__voxQueryListeners` / `onQueryInvalidated` / `invalidateQueries` / `invalidateTag`, mutation invalidation + optimistic rollback wrappers, and SSE-backed `subscribe_<name>` (`new EventSource(...)`, zero `setInterval` polling) for `@live` queries.

## Tests & Verification
- `crates/vox-compiler/tests/framework_upgrades_test.rs`: `2 passed; 0 failed` (`fmwk_01_02_route_search_schema_and_loader_prop_flow`, `fmwk_03_04_05_mutation_invalidates_live_queries_and_cache_purity`).
- `crates/vox-codegen/tests/framework_upgrades_codegen_test.rs`: `2 passed; 0 failed` (`routes.manifest.ts` search/loader/error emit; `vox-client.ts` `invalidateQueries`/`invalidateTag`/`EventSource` SSE without `setInterval`; `AppContractModule` projection).
- `cargo test -p vox-compiler --test it no_audit_rule_collides_with_compiler_diagnostic_code`: `1 passed; 0 failed`.
- `cargo test -p vox-compiler --lib app_contract`: `4 passed; 0 failed`.
- `cargo test -p vox-codegen --lib`: `471 passed; 0 failed; 4 ignored`.
- `cargo test -p vox-codegen --test it`: `51 passed; 0 failed`.
- `cargo test -p vox-rn-codegen`: `40` unit + `1` `mobile_emit_test` + `13` `rn_lifecycle_test` + `1` `vuv2_parity_test` = `55 passed; 0 failed`.
- `cargo run -p vox-arch-check`: `0` new violations (only pre-existing `crates/vox-corpus/src/corpus/rust_v98_exec/bank_v99/parsing_bits.rs:853`).
