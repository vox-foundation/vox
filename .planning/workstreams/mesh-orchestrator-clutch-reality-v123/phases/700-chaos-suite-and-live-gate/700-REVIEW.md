# Phase 700 Code Review (`--fix`)

**Date:** 2026-12-27
**Scope:**
- `crates/vox-mesh-transport/src/endpoint.rs`
- `crates/vox-mesh-transport/src/lib.rs`
- `crates/vox-ml-cli/src/commands/mesh_cli.rs`
- `.planning/mesh-audit/MESH_REALITY_VS_FANTASY.md`
- `docs/src/architecture/mesh-orchestrator-reality-audit-2026.md`

## Findings & Fixes Applied

| ID | Severity | Location | Finding | Resolution |
|---|---|---|---|---|
| `CR-700-01` | Warning | `crates/vox-ml-cli/src/commands/mesh_cli.rs` (`resolve_trusted_peer`) | Empty or whitespace-only `query` matched every trusted peer via `endpoint_id.starts_with("")` (returning either the sole peer silently or an ambiguous prefix error). | Added explicit empty-query guard (`if q.is_empty() { anyhow::bail!(...); }`) and unit assertion `resolve_trusted_peer(&rows, "").is_err()`. |
| `CR-700-02` | Warning | `crates/vox-ml-cli/src/commands/mesh_cli.rs` (`MeshCli::Exec`) | Early `?` return on `connect`/`open_bi`/`write_frame`/`read_frame` skipped `ep.close().await`, dropping the `iroh::Endpoint` ungracefully. | Wrapped the connect/stream/frame exchange in an inner async block and called `ep.close().await` unconditionally before propagating `resp_res?`. |

## Verification

- `rustfmt --edition 2024 crates/vox-mesh-transport/src/endpoint.rs crates/vox-mesh-transport/src/lib.rs crates/vox-ml-cli/src/commands/mesh_cli.rs` → `exit 0`
- `cargo test --broker-run-timeout 900 -p vox-mesh-transport --lib bind_on_port` → **`1 passed; 0 failed`** (`0.11s`)
- `cargo test --broker-run-timeout 900 -p vox-ml-cli --features populi --lib mesh_cli` → **`8 passed; 0 failed`** (`0.21s`, post-fix)
- Live 2-PC physical verification (`Mac aarch64-apple-darwin` ↔ `Windows x86_64-pc-windows-msvc`): symmetric bidirectional `verify-live` (`reachable_peers_count: 1`), dead-peer drop (`1` → `0`), fail-closed `mesh exec` (`ok: false`, `"spawn vox: program not found"`), and live `mesh exec` after installing `vox.exe` on Windows (`ok: true`, `"mesh-exec-ok\n"`).

## Status

All Critical/Warning findings resolved and verified. Ready to ship.
