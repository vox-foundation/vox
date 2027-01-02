//! `vox ci` — repository guard checks (SSOT, manifests, feature matrix) without shell/Python.

pub mod capability_index;
mod capability_sync;
pub mod cli_synonyms;
mod command_compliance;
pub mod command_sync;
pub mod config_aggregate;
pub(crate) mod docs_cli_claims;
pub(crate) mod docs_orphan_pages;
pub(crate) mod docs_system_parity;
mod eval_matrix;
mod exec_policy_contract;
mod gui_catalog_parity;
pub(crate) mod gui_cli_claims;
mod gui_command_backends;
pub(crate) mod gui_coverage_exemptions;
pub(crate) mod gui_coverage_gate;
mod gui_surface_coverage;
pub mod gui_surface_registry;
pub mod mcp_vox_surface_parity;
mod mermaid_baseline;
mod operations_catalog;
mod operations_catalog_exposure;
mod pipeline_parity;
mod policy_allowlist_parity;
mod policy_registry;
mod pre_push;
mod profile_parity;
mod providers;
mod release_build;
pub mod release_smoke;
#[cfg(test)]
mod sccache_workflow_guard;
mod status;
pub mod transfer_budget_report;
pub mod workspace_artifacts;

pub(crate) mod run_body;

use anyhow::Result;

pub use vox_cli_ci::cmd_enums::{
    CiCmd, CoolifyEvalCmd, CoverageGateMode, DocInventoryCmd, DocsRealityAuditCmd, EvalMatrixCmd,
    GovernanceGateMode, GrammarDriftEmit, MensScorecardCmd, OperationsSyncTarget, ScalingAuditCmd,
};
// Shared ci helpers + constants moved to vox-cli-ci; re-exported so the guards still
// living here keep using `super::repo_root` / `super::constants` etc.
pub use vox_cli_ci::constants;
pub use vox_cli_ci::{cargo_bin, nvcc_available, nvcc_version_command, repo_root};

/// Run `vox ci` subcommand.
pub async fn run(cmd: CiCmd) -> Result<()> {
    run_body::run(cmd).await
}
