# Phase 601 Context: Best-of-Frameworks Language Upgrades (`FMWK-01..05`)

- **Workstream:** `vuv-svelte-tauri-flywheel-v110`
- **Auto-approved architectural choices (per A1):**
  - Keep Vox's existing keyword endpoint syntax (`query`, `mutation`, `server`) and do NOT revive retired `@query`/`@mutation`/`@endpoint` forms (`head.rs:335`).
  - Expose framework upgrades via composable keyword options and existing decorator conventions:
    - Route `with` clauses accept `search: { field: Type [= default], ... }` alongside `loader:`, `pending:`, and `error:`.
    - Endpoints accept `mutation(invalidates: [q1, q2], optimistic: opt_fn) name(...)` (plus `@mutation` if legacy? No — keep `mutation(...)` keyword args AND `@cache(ttl: "...", tags: [...], vary: [...])` / `@live` decorators above `query` / `server`).
    - Both `query(live: true)` and `@live query ...` produce `HirEndpointFn.is_live = true`.
    - Both `@cache(ttl: "...", tags: [...], vary: [...]) query ...` and `query(cache: "30s", tags: [...], vary: [...])` produce `HirCachePolicy`.
- **Verification Discipline:** RED -> GREEN TDD with negative compile-error mutations + codegen emit assertions, formatting touched `.rs` files via `rustfmt --edition 2024`.
