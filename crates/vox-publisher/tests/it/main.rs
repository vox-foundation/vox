//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]

#[allow(dead_code)]
#[path = "../common/mod.rs"]
mod common;
mod dry_run_tests;
mod extracted_claims_overrides_citation_heuristic;
mod http_mock_publish;
mod novelty_bundle_contract_parity;
mod novelty_golden_harness;
mod provider_atlas;
mod route_simulation_golden;
mod routing_policy_tests;
mod scholarly_openreview_mock_test;
mod scholarly_orcid_works_mock_test;
mod scholarly_zenodo_mock_test;
mod scientia_novelty_acceptance;
mod three_vector_gates;
mod trust_snapshot;
mod zenodo_autofill_sandbox_fixture_test;
