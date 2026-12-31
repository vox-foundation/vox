#![allow(unsafe_code)]
//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]

mod agy_delegate_smoke;
mod agy_pipeline_smoke;
mod autonomous_chat_research_test;
mod autonomous_tool_dispatch_tests;
mod boot_requires_guard;
mod capability_tool_dispatch;
#[allow(dead_code)]
#[path = "../common/mod.rs"]
mod common;
mod daemon_extra_tests;
mod doubt_task_oplog_test;
mod floor_entry_points_tests;
mod gsd_tools_e2e;
mod history_tool_dispatch;
mod hitl_rehydrate_on_restart_tests;
mod kb_findings_capture;
mod kb_findings_gui;
mod kb_legacy_migration;
mod kb_retrieval_tavily;
mod kb_retrieval_tiers;
mod kb_status_inbox;
mod mcp_fixture_chat;
mod pending_approvals_floor_tests;
mod pending_approvals_tests;
mod research_search_mcp_test;
mod retrieval_evidence_context_envelope_contract;
mod skill_compiler_via_plugin;
mod stdio_daemon_routing_tests;
mod telemetry_cache_miss;
mod trace_propagation;
mod transfer_budget;
mod validate_diagram_tool;
mod validate_vuv_effect;
mod webhook_plugin_e2e;
