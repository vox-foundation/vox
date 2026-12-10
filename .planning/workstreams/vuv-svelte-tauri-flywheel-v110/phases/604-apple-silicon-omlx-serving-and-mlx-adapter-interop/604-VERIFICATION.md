# Phase 604 Verification — Apple Silicon `oMLX` Serving & MLX Adapter Interop (`OMLX-01..04`)

Status: **PASS** (`4/4` requirements verified)

## Verification Ledger

| Check | Command | Observed Result |
|---|---|---|
| `OMLX-01` Secrets Spec | `cargo test -p vox-secrets` | `136 passed; 0 failed` (`131 + 1 + 4`, `1` ignored) |
| `OMLX-01` Secrets Contracts | `cargo run -p vox-cli -- ci secrets-contracts` | `secrets-contracts OK: 514 secrets` |
| `OMLX-01` Parity & Guard | `./target/debug/vox ci secrets-parity`, `secret-env-guard` | `secrets-parity OK`, `secret-env-guard OK` |
| `OMLX-01` Egress Resolver | `cargo test -p vox-config --features llm-egress --lib resolve_egress` | `8 passed; 0 failed` |
| `OMLX-01` Orchestrator Core | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-orchestrator --lib` | `1486 passed; 0 failed` |
| `OMLX-01` MCP Endpoints | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-orchestrator-mcp --lib provider_endpoints` | `2 passed; 0 failed` |
| `OMLX-01` MCP Prefix KV Cache | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-orchestrator-mcp --lib agent_loop::tests` | `28 passed; 0 failed` |
| `OMLX-01` MCP Route Policy | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-orchestrator-mcp --lib model_route_policy` | `57 passed; 0 failed` |
| `OMLX-02` Layout Mapper | `cargo test -p vox-hf-layout` | `36 passed; 0 failed` |
| `OMLX-02` MLX Exporter | `cargo test -p vox-plugin-mens-candle-core --lib mlx_export` | `3 passed; 0 failed` |
| `OMLX-03` Multi-Spoke `EnginePool` & `Visus` | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-orchestrator --lib omlx_engine_pool` | `1 passed; 0 failed` |
| `OMLX-03` Metal Residency Preflight | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-ml-cli --features gpu --lib preflight` | `9 passed; 0 failed` |
| `OMLX-04` Egress VLM + Rerank | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-llm-egress` | `36 passed; 0 failed` (lib) + `17 passed; 0 failed` (`wire_mock`) |
| `OMLX-04` Runtime Embed/Rerank + Offline Fallback | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-actor-runtime --lib embed` | `5 passed; 0 failed` |
| `OMLX-04` Search Rerank Integration | `NO_PROXY=127.0.0.1,localhost cargo test -p vox-search --lib embeddings` | `3 passed; 0 failed` |
| Architecture Boundary Check | `cargo run -p vox-arch-check` | `0` layer/crate-edge violations on Phase 604 crates (`1` pre-existing `no-hardcoded-abs-path` error in unrelated `crates/vox-corpus/src/corpus/rust_v98_exec/bank_v99/parsing_bits.rs:853`) |
