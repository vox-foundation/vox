---
phase: 578
workstream: mens-learner-compaction-v98
title: "Append-Only vox.trace_event.v1 Session Trace Log"
completed_at: 2026-12-03
requirements:
  - TRACE-01
  - TRACE-02
  - TRACE-03
  - TRACE-04
  - TRACE-05
---

# Phase 578 Summary: Append-Only `vox.trace_event.v1` Session Trace Log

## Delivered

- **Trace Event Contract & Additive Schema (`TRACE-01`, `TRACE-05`):**
  - Added [`contracts/telemetry/trace-event.v1.schema.json`](../../../../contracts/telemetry/trace-event.v1.schema.json) (`additionalProperties: true` for forward compatibility) and registered `telemetry-trace-event-v1-schema` in [`contracts/index.yaml`](../../../../contracts/index.yaml).
  - Extended [`crates/vox-db/src/schema/domains/agents.rs`](../../../../crates/vox-db/src/schema/domains/agents.rs) with additive nullable columns (`turn_id`, `trace_id`, `seq`, `schema_version`, `redaction_version`, `consent_tier`, `actor`, `parent_event_id`) on `agent_session_events` and (`turn_id`, `tool_call_id`) on `agent_operations`; bumped `BASELINE_VERSION` to `100` in [`crates/vox-db/src/schema/manifest.rs`](../../../../crates/vox-db/src/schema/manifest.rs) and [`contracts/db/baseline-version-policy.yaml`](../../../../contracts/db/baseline-version-policy.yaml).
  - Added idempotent legacy upgrade helper `ensure_v98_trace_event_columns` + `idx_agent_session_events_turn` in [`crates/vox-db/src/store/open.rs`](../../../../crates/vox-db/src/store/open.rs), typed DB helpers (`TraceEventWrite`, `TraceEventRow`, `append_trace_event`, `load_trace_events_for_session`, `delete_trace_events_for_session`, `record_operation_linked`, `load_agent_operation_trace_links_for_session`, `count_agent_events_by_type`) in [`crates/vox-db/src/store/ops_agents.rs`](../../../../crates/vox-db/src/store/ops_agents.rs), and retention bounds in [`contracts/db/retention-policy.yaml`](../../../../contracts/db/retention-policy.yaml).
  - Added schema/upgrade/unknown-key round-trip tests in [`crates/vox-db/tests/trace_event_contract.rs`](../../../../crates/vox-db/tests/trace_event_contract.rs).

- **Unified Redaction & Local Opt-In Trace Log (`TRACE-02`, `TRACE-03`, `TRACE-05`):**
  - Consolidated secret redaction into [`crates/vox-redact/src/lib.rs`](../../../../crates/vox-redact/src/lib.rs) (`REDACTION_VERSION = "vox-redact-v2"`, `redact_with_count`, `contains_secret`) and removed duplicate `secret_regexes()` from [`crates/vox-corpus/src/corpus/harness_union.rs`](../../../../crates/vox-corpus/src/corpus/harness_union.rs).
  - Added `OrchestratorConfig::training_trace_capture_enabled` (default `false`) in [`crates/vox-orchestrator/src/config/`](../../../../crates/vox-orchestrator/src/config/orchestrator_fields.rs).
  - Created [`crates/vox-orchestrator-mcp/src/trace_log.rs`](../../../../crates/vox-orchestrator-mcp/src/trace_log.rs) with `TraceProvenance`, `TraceLabel`, `is_training_capture_enabled`, `harness_git_sha` (via `GitExec`), CAS deduplication (`store_large_text_or_inline` using `trace_blob`), and redacted writes to `agent_session_events` (zero writes to `telemetry_upload_spool`).

- **Agent Loop Turn Tracing & Late Feedback Labels (`TRACE-02`, `TRACE-03`, `TRACE-04`):**
  - Propagated `(session_id, turn_id, tool_call_id)` via `CURRENT_TOOL_TRACE` in [`crates/vox-orchestrator-mcp/src/dispatch.rs`](../../../../crates/vox-orchestrator-mcp/src/dispatch.rs) and [`crates/vox-orchestrator-mcp/src/operation_capture.rs`](../../../../crates/vox-orchestrator-mcp/src/operation_capture.rs) (`spawn_capture_linked`).
  - Wired linked turn lifecycle events (`user_msg`, `llm_request` with single CAS `system_prompt_ref` on iteration 0, `llm_response` with `TraceProvenance`, `tool_call`, `tool_result`, `tool_error` / `verification_failed` `label`, `harness_intervention`, `turn_end`) across [`crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs`](../../../../crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs) and [`batch_and_eval_gate.rs`](../../../../crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/batch_and_eval_gate.rs).
  - Converted Auto-DPO contrast repairs from opaque `agent_events` inserts to structured `label` events (`signal: "auto_dpo_repair"`).
  - Wired late-feedback `label` emitters in [`try_agent_turn.rs`](../../../../crates/vox-orchestrator-mcp/src/chat_tools/chat/message/try_agent_turn.rs) (`reask_resolution`), [`oplog.rs`](../../../../crates/vox-orchestrator-mcp/src/vcs_tools/oplog.rs) (`oplog_undone`), [`feedback_tools.rs`](../../../../crates/vox-orchestrator-mcp/src/feedback_tools.rs) (`feedback_overrule` / `feedback_resolved`), and [`history.rs`](../../../../crates/vox-orchestrator-mcp/src/chat_tools/chat/history.rs) (`turn_cancelled`).

- **`vox learner` CLI & SSOT Contracts (`TRACE-05`):**
  - Added [`crates/vox-cli/src/commands/learner.rs`](../../../../crates/vox-cli/src/commands/learner.rs) (`vox learner export --session <id> [--out <path>]`, `vox learner delete --session <id>`) and registered it in CLI dispatch, `command-registry.yaml`, `catalog.v1.yaml`, `capability-registry.yaml`, `crate-graph.v1.json`, `command_catalog_paths_baseline.txt`, and `docs/src/reference/cli.md`.
