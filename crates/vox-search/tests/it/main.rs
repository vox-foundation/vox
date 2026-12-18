//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]

mod a2a_contract_smoke;
#[allow(dead_code)]
#[path = "../common/mod.rs"]
mod common;
mod deterministic_lanes_ci_test;
mod domain_penalty_test;
mod dual_lane_policy_test;
mod egress_guard_test;
mod execute_search_plan_smoke;
mod ingest_markdown_tree;
mod kb_eval_determinism;
mod kb_eval_gate;
mod kb_eval_golden_contract;
mod keyless_providers_test;
mod live_lane_benchmarks;
mod mens_research_subagent_test;
mod parallel_exploration_test;
mod partial_harvest_resilience_test;
mod policy_default_smoke;
mod qdrant_client_mock;
mod quota_tracker_test;
mod search_circuit_breaker_test;
mod search_report_test;
mod spa_fallback_test;
mod tantivy_mirror_removed;
mod tavily_extract_test;
mod term_density_reranker_test;
mod web_capture_test;
mod web_dispatcher_searxng_mock;
mod web_leg_toggle_test;
