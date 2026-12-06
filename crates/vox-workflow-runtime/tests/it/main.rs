//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]
mod activity_identity;
mod activity_result_cache;
mod codegen_roundtrip;
mod crash_replay;
mod crash_windows;
mod durability_compiles;
mod durable_signal;
mod durable_timer;
mod hir_context;
mod hir_context_double_set;
mod hir_context_unset;
mod in_memory_tracker;
mod journal_schema_conformance;
mod real_activity_execution;
mod return_extract;
mod runtime_branching;
mod scheduled_basic;
mod voxdb_tracker_basic;
mod workflow_patch;
mod workflow_tracker_tests;
