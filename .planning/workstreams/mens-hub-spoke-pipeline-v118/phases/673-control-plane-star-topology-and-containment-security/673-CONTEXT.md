# Phase 673 Context: Control-Plane Star Topology, Meta Rule-of-2, MCP Pinning & Offline Privacy Ledger

**Date:** 2026-12-17
**Milestone:** `v11.8` (`mens-hub-spoke-pipeline-v118`)
**Requirements:** `CTRL-01`, `CTRL-02`, `CTRL-03`, `CTRL-04`, `CTRL-05`, `CTRL-06`

## Decisions & Constraints
1. **Star Topology (`CTRL-01`):** `DispatchConfig::default().max_chain_depth = 1` (prevent recursive subagent chains), `max_concurrent_workers = 7`, single-file `.vox` edits forced to `DispatchDecision::Inline`.
2. **Kernel/User Boundary (`CTRL-02`):** `KernelLeadHub` strips direct file write/edit tools during fan-out; `UserLeafWorker` strips `Task`/`invoke_subagent`, stays `<= 150` prompt lines, and returns `LeafWorkerReceiptV1`.
3. **Meta Rule-of-2 (`CTRL-03`):** Track `SessionRiskAxes` in `profiles.rs` and fail closed if untrusted input, private workspace/Clavis access, and external egress/mutation coincide.
4. **MCP Pinning (`CTRL-04`):** Pin `BLAKE3` digests (via `vox_crypto::secure_hash`) of `tools/list` metadata and reject `@latest`/`:latest` args.
5. **Offline & Privacy Ledger (`CTRL-05`):** Loopback-only guard (`127.0.0.0/8`, `::1`, `localhost`), proxy/redirect block when `--offline`, and `GET /v1/privacy/ledger` in `vox-populi`.
6. **Red-Team CI (`CTRL-06`):** `contracts/kb/redteam/injecagent-wasp.v1.jsonl` (`>= 24` cases across 4 classes) verified in tests.
