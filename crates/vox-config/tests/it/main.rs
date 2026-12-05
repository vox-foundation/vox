#![allow(unsafe_code)]
//! Merged integration tests: one binary instead of one per file.
#![allow(missing_docs)]
mod config_cross_module;
mod config_watch;
mod cross_module_smoke;
mod expand;
mod graphify_lexical;
mod graphify_status;
mod llm_egress_feature_isolation;
mod llm_registry_parity;
mod llm_registry_view;
mod model_defaults_test;
mod orchestrator_config_reactive;
mod semcov_wave36_tests;
mod snapshot_cache_benchmark;
mod snapshot_cache_counting_shim;
mod snapshot_config_watch_wiring;
mod vox_home_and_data_dir_containment;
mod voxconfig_cache;
