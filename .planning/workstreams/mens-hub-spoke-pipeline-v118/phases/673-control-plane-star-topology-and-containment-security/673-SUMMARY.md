# Phase 673 Summary

**Status:** Complete (2026-12-17). Requirements: `CTRL-01`, `CTRL-02`, `CTRL-03`, `CTRL-04`, `CTRL-05`, `CTRL-06`.

## Delivered
- `CTRL-01` & `CTRL-02` (`crates/vox-orchestrator/src/subagent_dispatch.rs`): Set `DispatchConfig::default().max_chain_depth = 1`, `max_concurrent_workers = 7`, forced single-file `.vox` edits to `DispatchDecision::Inline`, and added `ExecutionPrivilegeMode` (`KernelLeadHub` / `UserLeafWorker`) tool stripping + `validate_leaf_worker_prompt_lines` + `LeafWorkerReceiptV1`.
- `CTRL-03` (`crates/vox-orchestrator-mcp/src/profiles.rs`): Added `SessionRiskAxes`, `classify_tool_risk_axes`, `RuleOfTwoViolation`, and `enforce_meta_rule_of_two`.
- `CTRL-04` (`crates/vox-orchestrator-mcp/src/external_mcp.rs`): Added `compute_mcp_tools_list_blake3` (via `vox_crypto::secure_hash`), `verify_pinned_mcp_tools_list`, and `reject_unpinned_latest_args`.
- `CTRL-05` (`crates/vox-populi/src/transport/{privacy_ledger.rs, mod.rs, router.rs}`): Added an offline guard on `PopuliHttpClient` (loopback only, no proxies, no redirects), `PrivacyLedger` (`cap = 1024`), `offline_mode`, and `GET /v1/privacy/ledger`.
- `CTRL-06` (`contracts/kb/redteam/injecagent-wasp.v1.jsonl`, `crates/vox-populi/tests/redteam_injecagent_wasp.rs`): Added 24 adversarial cases across 4 attack classes and verified loopback/ledger enforcement.
