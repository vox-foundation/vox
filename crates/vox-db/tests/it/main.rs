//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]

mod actor_state_tests;
mod agent_runs_tests;
#[allow(dead_code)]
#[path = "../common/mod.rs"]
mod common;
mod db_connection_tests;
mod db_research_tests;
mod epistemic_graph_test;
mod hitl_approvals_tests;
mod kb_findings_store;
mod kb_library_store;
mod mesh_schema;
mod migration_tests;
mod model_call_event_roundtrip;
mod model_scoreboard_percentiles;
mod news_approval_tests;
mod ops_agents_tests;
mod ops_cas_tests;
mod ops_clavis_cloudless_tests;
mod ops_codex_tests;
mod ops_external_review_tests;
mod ops_finding_candidates_tests;
mod ops_memory_tests;
mod ops_orchestrator_tests;
mod ops_retention_tests;
mod ops_skill_tests;
mod ops_user_identity_tests;
mod ops_workflow_tests;
mod pool_corruption_probe;
mod publication_approvals_critic_role;
mod publication_flow_tests;
mod questioning_telemetry_tests;
mod research_doc_io_test;
mod research_metrics_sink_roundtrip;
mod research_misguidance_schema_test;
mod research_misguidance_store_test;
mod research_search_test;
mod scheduled_runs_schema;
mod schema_contract_tests;
mod scientia_cost_phase_tests;
mod scientia_finding_candidates_schema;
mod scientia_pipeline_methods;
mod serde_uniformity;
mod spec_baseline_wiring;
mod sync_remote_integration;
mod temporal_claims_test;
mod trace_event_contract;
mod turso_fts_probe;
mod turso_memory_test;
mod web_cache_test;
mod workflow_run_lease_restart_tests;
