//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]

mod ast_tests;
mod atlas_floor_tests;
mod cache_tests;
mod cli_ingest_tests;
mod cluster_tests;
#[allow(dead_code)]
#[path = "../common/mod.rs"]
mod common;
mod coverage_cli_tests;
mod crate_model_tests;
mod crate_summary_tests;
mod gc_tests;
mod history_api_tests;
mod history_git_tests;
mod history_ingest_tests;
mod lens_tests;
mod manifest_tests;
mod overlay_tests;
mod reachability_tests;
mod reader_tests;
mod rebuild_tests;
mod registry_ingest;
mod snapshot_tests;
mod symbol_identity_tests;
