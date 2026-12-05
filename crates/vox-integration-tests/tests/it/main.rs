#![allow(missing_docs)]
//! Merged integration tests: one binary instead of one per file (each binary is a separate link).
//! Test names keep their file as a module prefix: it::<file>::<test>.
#![allow(unsafe_code, dead_code, non_snake_case)]
mod a2a_mcp_test;
mod actor_dispatch_e2e_test;
mod actor_gc_sandbox_test;
mod agent_mcp_roundtrip_test;
mod chat_harness_regression_test;
mod chatbot_integration_test;
mod cli_test;
mod db_typeck_test;
mod docker_healthcheck_contract_test;
mod docs_syntax_verify_test;
mod emit_routing_gate;
mod golden_test_quality_gate;
mod golden_typecheck_gate;
mod lsp_capabilities_test;
mod lsp_test;
mod mcp_project_init_test;
mod memory_retrieval_envelope_smoke;
mod mens_system_prompt_syntax_test;
mod metamorphic_axiom_test;
mod orchestrator_bootstrap_surface_parity_test;
mod orchestrator_e2e_test;
mod pipeline_env_test;
mod pipeline_test;
mod prompt_canonical_guardrails_test;
mod repo_shared_ops_lifecycle_test;
mod repository_ssot_test;
mod scalar_mapping_ssot_test;
mod skill_add_remove_test;
mod skill_mcp_permissions_test;
mod skill_mcp_sandbox_test;
mod skill_proposal_test;
mod speech_pipeline_stage_probe_test;
mod stream_emit_test;
mod ts_emit_corpus_sync_test;
mod typeck_test;
mod workflow_integration_test;
mod workflow_recovery_test;
mod workspace_mcp_federation_test;
