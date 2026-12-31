//! SSOT / matrix guard implementations for `vox ci`.

use anyhow::{Result, anyhow};
use std::process::Command;

use super::command_compliance;
use super::command_sync;
use super::eval_matrix;
use super::exec_policy_contract;
use super::release_build;
use super::{cargo_bin, repo_root};
use vox_cli_ci::canonical_docs;
use vox_cli_ci::check_links;
use vox_cli_ci::cmd_enums::{
    CiCmd, DocInventoryCmd, DocsRealityAuditCmd, EvalMatrixCmd, MensScorecardCmd,
    OperationsSyncTarget,
};
use vox_cli_ci::completion_quality;
use vox_cli_ci::contracts_index;
use vox_cli_ci::coverage_gates;
use vox_cli_ci::determinism_audit;
use vox_cli_ci::doctest_md;
use vox_cli_ci::grammar_ssot_parity;
use vox_cli_ci::mens_scorecard;
use vox_cli_ci::parse_status;
use vox_cli_ci::scaling_audit;
use vox_cli_ci::scientia_heuristics_parity;
use vox_cli_ci::scientia_novelty_ledger_contract;
use vox_cli_ci::scientia_worthiness_contract;

/// Helpers live in `ci/run_body_helpers/`; `#[path]` keeps them out of `ci/run_body/` (submodule rule).
#[path = "run_body_helpers/mod.rs"]
pub(crate) mod run_body_helpers;

use run_body_helpers::{
    MensGateOpts, check_codex_ssot, check_docs_ssot, check_no_vox_dei, check_workflow_scripts,
    run_build_timings, run_corpus_decl_coverage, run_cuda_features, run_cuda_release_build,
    run_data_ssot_guards, run_feature_matrix, run_grammar_drift, run_grammar_export_check,
    run_k_complexity_budget, run_manifest, run_mens_gate, run_operator_env_guard,
    run_query_all_guard, run_repo_guards, run_script_hygiene, run_secret_env_guard,
    run_secrets_contracts, run_secrets_cutover_audit, run_secrets_cutover_gates,
    run_secrets_parity, run_source_token_budget, run_spoke_check, run_spoke_policy_guard,
    run_sql_surface_guard, run_ssot_audit, run_ssot_drift, run_syntax_k_v11_check,
    run_toestub_scoped_roots, run_toestub_self_apply, run_turso_import_guard,
};

use vox_cli_ci::retired_symbol_check;

/// Whether a `vox ci` subcommand must pass the stale-binary freshness guard.
///
/// `false` for commands whose result is not the final verdict.
///
/// `ArtifactAudit` is exempt because it is read-only (never deletes,
/// never mutates the workspace) and produces an inventory, not a pass/fail guard
/// verdict, so a stale binary running outdated retention logic against a live tree
/// is a stale *report*, not a false CI signal. `ArtifactPrune` is deliberately NOT
/// exempted here: it deletes, and a stale binary running outdated retention logic
/// against a live tree while deleting is exactly what this guard exists to prevent.
///
/// `Status` is exempted for the same read-only reason, and MUST stay exempt: hook
/// modes (`--hook`/`--changed-only`) are invoked by git/Claude Code hooks with
/// `|| true`, so a refusal here would silently and permanently stop CI status from
/// ever reaching an agent on a stale installed binary.
///
/// `CheckChanged` is advice before a push and hosted CI is the gate, as for the push hook. It
/// warns about a stale binary itself. It is not read-only: its fast tier repairs files, so it
/// lists the files that the tier changed.
fn should_enforce_freshness(cmd: &CiCmd) -> bool {
    !matches!(
        cmd,
        CiCmd::ArtifactAudit { .. } | CiCmd::Status { .. } | CiCmd::CheckChanged { .. }
    )
}

/// Run `vox ci` subcommand.
#[inline(never)]
pub async fn run(cmd: CiCmd) -> Result<()> {
    let root = repo_root();
    // A stale `vox` binary runs outdated guard logic/allowlists, so its `vox ci`
    // verdict would not reflect the current source. Refuse rather than mislead.
    if should_enforce_freshness(&cmd) {
        crate::freshness::enforce_for_ci(&root)?;
    }

    // Per-gate status capture (Phase 1c). Only registry-backed gates are tracked;
    // others record nothing (honest grey). Disabled via VOX_NO_POLICY_STATUS=1.
    let gate_id = cmd.gate_policy_id();
    let started = std::time::Instant::now();

    let result: Result<()> = match cmd {
        CiCmd::BuildCacheDoctor => vox_cli_ci::doctor_build_cache::run(),
        CiCmd::Manifest => run_manifest(&root),
        CiCmd::PolicyRegistry { write } => {
            super::policy_registry::run_generate(&root, write).map_err(|e| anyhow!(e))
        }
        CiCmd::PolicyRegistryParity => {
            super::policy_registry::run_parity(&root).map_err(|e| anyhow!(e))
        }
        CiCmd::ConfigHygiene {
            update_baseline,
            write,
        } => {
            if write {
                vox_cli_ci::config_hygiene::write_registry(
                    vox_cli_ci::config_hygiene::WriteRegistryOpts { root: root.clone() },
                )
            } else {
                vox_cli_ci::config_hygiene::run(update_baseline)
            }
        }
        CiCmd::ConfigRegistryParity { update_baseline } => {
            vox_cli_ci::config_registry_parity::run(update_baseline)
        }
        CiCmd::ConfigGuiCodegen {
            check,
            fields,
            kb_facets,
        } => {
            if kb_facets {
                vox_cli_ci::kb_facets_ts::run(&root, check)
            } else if fields {
                vox_cli_ci::config_gui_codegen::run_fields(check)
            } else {
                vox_cli_ci::config_gui_codegen::run(check)
            }
        }
        CiCmd::CheckDocsSsot => check_docs_ssot(&root),
        CiCmd::GuiCatalogParity => super::gui_catalog_parity::run(&root),
        CiCmd::GuiCliClaims { report_only, json } => {
            super::gui_cli_claims::run(&root, report_only, json)
        }
        CiCmd::GuiVersionSync { write } => vox_cli_ci::gui_version_sync::run(&root, write),
        CiCmd::CrateApiSync { write } => vox_cli_ci::crate_api_docs::run(&root, write),
        CiCmd::WikiSync {
            write,
            polyglot,
            init,
            status,
            diff,
            repo_root,
            read_only,
            json,
            heal,
            since_commit,
            strict,
            auto_apply,
            apply_proposal,
            reject_proposal,
            enroll_anchors,
        } => {
            let target_root = repo_root.unwrap_or_else(|| root.clone());
            if enroll_anchors {
                let apply_write = write && !read_only;
                let rep = vox_doc_pipeline::claims::wiki_enroll::enroll_reader_code_anchors(
                    &target_root,
                    apply_write,
                )?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep)?);
                } else {
                    println!(
                        "wiki-sync enroll-anchors OK (write={}, scanned={}, already_anchored={}, enrolled={}, skipped={}, anchors_added={})",
                        apply_write,
                        rep.scanned_reader_pages,
                        rep.already_anchored_pages,
                        rep.enrolled_pages,
                        rep.skipped_no_high_confidence_anchor,
                        rep.total_anchors_added
                    );
                }
                return Ok(());
            }
            let ext_override = if read_only {
                let ctx = vox_repository::discover_repository_or_fallback(&target_root);
                vox_repository::vox_user_home_dir().ok().map(|h| {
                    vox_repository::external_repo_cache_root_under(&h, &ctx.repository_id)
                        .join("cache")
                        .join("openwiki")
                })
            } else {
                None
            };
            let out_opt = ext_override.as_deref();

            if heal {
                let rep =
                    vox_doc_pipeline::pipeline::openwiki_heal::heal_tier1_deterministic_with_range(
                        &target_root,
                        &[],
                        since_commit.as_deref(),
                        strict,
                        write && !read_only,
                        out_opt,
                    )
                    .map_err(|e| anyhow!(e))?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep)?);
                } else {
                    for warning in &rep.warnings {
                        eprintln!("warning: {warning}");
                    }
                    println!(
                        "openwiki tier-1 heal OK (llm_calls={}, impacted={}, updated_pages={}, repaired_anchors={})",
                        rep.llm_calls,
                        rep.blast_radius.impacted_docs.len(),
                        rep.updated_pages.len(),
                        rep.repaired_anchors
                    );
                }
                if apply_proposal.is_none() && reject_proposal.is_none() && !auto_apply {
                    return Ok(());
                }
            }

            if apply_proposal.is_some() || reject_proposal.is_some() || auto_apply {
                match vox_db::VoxDb::connect_default().await {
                    Ok(db) => {
                        if let Some(id) = apply_proposal.as_deref() {
                            let applied = vox_search::promotion::apply_staged_heal_proposal(
                                &db,
                                &target_root,
                                id,
                                "ci-operator",
                                Some("Applied via `vox ci wiki-sync --apply-proposal`"),
                            )
                            .await?;
                            if json {
                                eprintln!("Applied heal proposal `{id}` -> {}", applied.display());
                            } else {
                                println!("Applied heal proposal `{id}` -> {}", applied.display());
                            }
                        } else if let Some(id) = reject_proposal.as_deref() {
                            let ok = db
                                .kb_heal_proposal_update_status(
                                    id,
                                    "rejected",
                                    Some("ci-operator"),
                                    Some("Rejected via `vox ci wiki-sync --reject-proposal`"),
                                )
                                .await?;
                            if json {
                                eprintln!("Rejected heal proposal `{id}` (found={ok})");
                            } else {
                                println!("Rejected heal proposal `{id}` (found={ok})");
                            }
                        } else {
                            let ctx = vox_repository::discover_repository_or_fallback(&target_root);
                            let count = auto_apply_approved_heal_proposals(
                                &db,
                                &ctx.repository_id,
                                &target_root,
                            )
                            .await?;
                            if json {
                                eprintln!("Auto-applied {count} approved Tier-2 heal proposal(s).");
                            } else {
                                println!("Auto-applied {count} approved Tier-2 heal proposal(s).");
                            }
                        }
                    }
                    Err(connect_err) => {
                        let client = vox_cli_research::daemon_tool::daemon_client()
                            .await
                            .map_err(|daemon_err| {
                                anyhow!(
                                    "canonical VoxDb connect failed ({connect_err}); daemon IPC fallback failed ({daemon_err})"
                                )
                            })?;
                        let root_str = target_root.display().to_string();
                        if let Some(id) = apply_proposal.as_deref() {
                            let res = vox_cli_research::daemon_tool::tool_call(
                                &client,
                                "vox_repo_catalog_refresh",
                                serde_json::json!({
                                    "action": "wiki_heal_apply",
                                    "path": root_str,
                                    "proposal_id": id,
                                    "reviewed_by": "ci-operator",
                                    "review_note": "Applied via `vox ci wiki-sync --apply-proposal`",
                                }),
                            )
                            .await?;
                            let path_str = res.get("path").and_then(|v| v.as_str()).unwrap_or("");
                            println!("Applied heal proposal `{id}` -> {path_str}");
                        } else if let Some(id) = reject_proposal.as_deref() {
                            let res = vox_cli_research::daemon_tool::tool_call(
                                &client,
                                "vox_repo_catalog_refresh",
                                serde_json::json!({
                                    "action": "wiki_heal_reject",
                                    "path": root_str,
                                    "proposal_id": id,
                                    "reviewed_by": "ci-operator",
                                    "review_note": "Rejected via `vox ci wiki-sync --reject-proposal`",
                                }),
                            )
                            .await?;
                            let ok = res
                                .get("updated")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if json {
                                eprintln!("Rejected heal proposal `{id}` (found={ok})");
                            } else {
                                println!("Rejected heal proposal `{id}` (found={ok})");
                            }
                        } else {
                            let ctx = vox_repository::discover_repository_or_fallback(&target_root);
                            let list_res = vox_cli_research::daemon_tool::tool_call(
                                &client,
                                "vox_repo_catalog_refresh",
                                daemon_wiki_heal_list_payload(&root_str, &ctx.repository_id),
                            )
                            .await?;
                            let mut count = 0usize;
                            for row in list_res
                                .get("proposals")
                                .and_then(|v| v.as_array())
                                .into_iter()
                                .flatten()
                            {
                                if !is_approved_proposal_json(row) {
                                    continue;
                                }
                                let Some(id) = row
                                    .get("id")
                                    .and_then(|v| v.as_str())
                                    .filter(|s| !s.is_empty())
                                else {
                                    continue;
                                };
                                let _ = vox_cli_research::daemon_tool::tool_call(
                                    &client,
                                    "vox_repo_catalog_refresh",
                                    serde_json::json!({
                                        "action": "wiki_heal_apply",
                                        "path": target_root.display().to_string(),
                                        "proposal_id": id,
                                        "reviewed_by": "ci-auto-apply",
                                        "review_note": "Auto-applied approved Tier-2 proposal",
                                    }),
                                )
                                .await?;
                                count += 1;
                            }
                            if json {
                                eprintln!("Auto-applied {count} approved Tier-2 heal proposal(s).");
                            } else {
                                println!("Auto-applied {count} approved Tier-2 heal proposal(s).");
                            }
                        }
                    }
                }
                return Ok(());
            }

            let is_canonical_vox = !(polyglot || init || status || diff || read_only)
                && target_root
                    .join("docs/src/architecture/layers.toml")
                    .is_file();

            if is_canonical_vox {
                let rep =
                    run_canonical_wiki_sync(&target_root, write, since_commit.as_deref(), strict)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep)?);
                } else {
                    for warning in &rep.warnings {
                        eprintln!("warning: {warning}");
                    }
                    if !rep.repaired_anchor_pages.is_empty() {
                        println!(
                            "auto-healed {} shifted line anchor page(s)",
                            rep.repaired_anchor_pages.len()
                        );
                    }
                    let updated_region_count: usize = rep
                        .inplace
                        .updated_regions
                        .iter()
                        .map(|(_, ids)| ids.len())
                        .sum();
                    println!(
                        "wiki-sync OK ({} subsystem hub files, {updated_region_count} in-place canonical region(s) updated across {} file(s); {} doc(s) with regions)",
                        rep.hub_count,
                        rep.inplace.updated_files.len(),
                        rep.inplace.files_with_regions
                    );
                }
                Ok(())
            } else if status {
                let rep =
                    vox_doc_pipeline::pipeline::openwiki::openwiki_status(&target_root, out_opt)
                        .map_err(|e| anyhow!(e))?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep)?);
                } else {
                    println!(
                        "openwiki status: initialized={} stale_pages={}/{} stacks={}",
                        rep.initialized,
                        rep.stale_pages,
                        rep.total_pages,
                        rep.detected_stacks.join(", ")
                    );
                }
                Ok(())
            } else if diff {
                let rep =
                    vox_doc_pipeline::pipeline::openwiki::openwiki_diff(&target_root, out_opt)
                        .map_err(|e| anyhow!(e))?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep)?);
                } else {
                    println!(
                        "openwiki diff: has_changes={} pages={} dir={}",
                        rep.has_changes,
                        rep.diffs.len(),
                        rep.wiki_dir
                    );
                }
                Ok(())
            } else if init {
                let rep =
                    vox_doc_pipeline::pipeline::openwiki::openwiki_init(&target_root, out_opt)
                        .map_err(|e| anyhow!(e))?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep)?);
                } else {
                    println!(
                        "openwiki init OK ({} pages, {} updated) -> {}",
                        rep.generated_pages.len(),
                        rep.updated_pages.len(),
                        rep.output_dir
                    );
                }
                Ok(())
            } else {
                let rep = vox_doc_pipeline::pipeline::openwiki::openwiki_build(
                    &target_root,
                    write,
                    out_opt,
                )
                .map_err(|e| anyhow!(e))?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&rep)?);
                } else {
                    println!(
                        "openwiki build OK (write={}, {} pages, {} changed) -> {}",
                        write,
                        rep.generated_pages.len(),
                        rep.updated_pages.len(),
                        rep.output_dir
                    );
                }
                Ok(())
            }
        }
        CiCmd::GuiSurfaceCoverage { write } => super::gui_surface_coverage::run(&root, write),
        CiCmd::GuiSurfaceRegistry {
            write,
            tighten,
            today,
        } => {
            if tighten {
                super::gui_surface_registry::tighten_baselines(&root)
            } else {
                let parsed_today = today
                    .as_deref()
                    .map(super::gui_surface_registry::parse_today)
                    .transpose()?;
                super::gui_surface_registry::run(&root, write, parsed_today)
            }
        }
        CiCmd::CapabilityIndex {
            write,
            tighten,
            refresh_coverage,
        } => {
            if refresh_coverage {
                super::capability_index::refresh_coverage_snapshot(&root)?;
            }
            if tighten {
                super::capability_index::tighten_baseline(&root)
            } else {
                super::capability_index::run(&root, write)
            }
        }
        CiCmd::GuiHonesty => vox_cli_ci::gui_honesty::run(&root),
        CiCmd::HarnessTrustGuard => {
            // Check 1 (args.get("user_approval")) lives in the always-on
            // retired-symbol scan (T0.1); run it first so a single `vox ci
            // harness-trust-guard` invocation covers the full T2.4
            // checklist without vox-cli-ci duplicating that pattern (see
            // crates/vox-cli-ci/src/harness_trust_guard.rs's module doc).
            retired_symbol_check::run(&root)?;
            vox_cli_ci::harness_trust_guard::run(&root)
        }
        CiCmd::ModelRoutingCheck => vox_cli_ci::model_routing_check::run(&root),
        CiCmd::CheckCodexSsot => check_codex_ssot(&root),
        CiCmd::ContractsIndex => contracts_index::run(&root),
        CiCmd::AiFixturesCoverage => vox_cli_ci::ai_fixtures_coverage::run(&root),
        CiCmd::ExecPolicyContract => exec_policy_contract::run(&root),
        CiCmd::OpenClawContract => vox_cli_ci::openclaw_contract::run(&root),
        CiCmd::OperationsVerify => super::operations_catalog::verify(&root),
        CiCmd::CliSynonyms { write } => super::cli_synonyms::run(&root, write),
        CiCmd::OperationsSync { target, write } => {
            let target = match target {
                OperationsSyncTarget::Catalog => "catalog",
                OperationsSyncTarget::Mcp => "mcp",
                OperationsSyncTarget::Cli => "cli",
                OperationsSyncTarget::Capability => "capability",
                OperationsSyncTarget::All => "all",
            };
            super::operations_catalog::sync(&root, target, write)
        }
        CiCmd::ScientiaWorthinessContract => scientia_worthiness_contract::run(&root),
        CiCmd::ScientiaHeuristicsParity => scientia_heuristics_parity::run(&root),
        CiCmd::ScientiaNoveltyLedgerContracts => scientia_novelty_ledger_contract::run(&root),
        CiCmd::SpeechRuntimeSuite {
            run_id,
            limit,
            eval_manifest,
            plugins_dir,
            skip_runtime,
        } => vox_cli_ci::speech_runtime_suite::run(
            &root,
            vox_cli_ci::speech_runtime_suite::SpeechRuntimeSuiteOpts {
                run_id,
                limit,
                eval_manifest,
                plugins_dir,
                skip_runtime,
            },
        ),
        CiCmd::SsotDrift => run_ssot_drift(&root),
        CiCmd::PrePush {
            quick,
            complete,
            full,
            ci,
            dry_run,
            act,
            report_json,
            include_slow,
            with_coverage,
            since,
            enforce_budgets,
            skip_complete,
        } => super::pre_push::run(
            &root,
            super::pre_push::PrePushOpts {
                quick,
                complete,
                full,
                ci,
                dry_run,
                act,
                report_json,
                include_slow,
                with_coverage,
                since,
                enforce_budgets,
                skip_complete,
            },
        ),
        CiCmd::TierBudgetCheck { junit, profile } => {
            vox_cli_ci::tier_budget_check::run(&root, &junit, &profile)
        }
        CiCmd::DevLoopAudit { json } => vox_cli_ci::dev_loop_audit::run(&root, json),
        CiCmd::SsotAudit => run_ssot_audit(&root).await,
        CiCmd::DataSsotGuards => run_data_ssot_guards(&root),
        CiCmd::DataStorageGuard(opts) => {
            let report = vox_cli_ci::data_storage_guard::run(&opts)?;
            if opts.json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            }
            if !report.violations.is_empty() {
                anyhow::bail!(
                    "DataStorageGuard failed with {} violations",
                    report.violations.len()
                );
            }
            Ok(())
        }
        CiCmd::FeatureMatrix => run_feature_matrix(&root),
        CiCmd::CompileMatrix => vox_cli_ci::compile_matrix::run(&root),
        CiCmd::RetirementAudit => vox_cli_ci::retirement_audit::run(&root),
        CiCmd::NoDeiImport => check_no_vox_dei(&root),
        CiCmd::AttentionEventLedgerParity => vox_cli_ci::attention_ledger_parity::run(&root),
        CiCmd::CheckSummaryDrift => {
            let cargo = cargo_bin();
            let st = Command::new(&cargo)
                .current_dir(&root)
                .args(["run", "-p", "vox-doc-pipeline", "--", "--check"])
                .status()?;
            if !st.success() {
                // Must EVALUATE to Err (not early-return) so the per-gate status
                // wrapper below records Fail; a bare `return` would leave a stale Pass.
                Err(anyhow!(
                    "SUMMARY.md is out of sync with docs/src. Run 'cargo run -p vox-doc-pipeline' to fix."
                ))
            } else {
                println!("SUMMARY.md is up to date.");
                Ok(())
            }
        }
        CiCmd::BuildDocs => {
            let cargo = cargo_bin();
            // 1. Generate SUMMARY.md
            let st = Command::new(&cargo)
                .current_dir(&root)
                .args(["run", "-p", "vox-doc-pipeline"])
                .status()?;
            if !st.success() {
                return Err(anyhow!("failed to generate SUMMARY.md"));
            }
            // 2. Run Astro build
            let docs_dir = root.join("docs-astro");
            let pnpm = crate::frontend::pnpm_executable();

            let st = Command::new(pnpm)
                .current_dir(&docs_dir)
                .args(["install", "--frozen-lockfile"])
                .status()?;
            if !st.success() {
                return Err(anyhow!("Astro pnpm install failed"));
            }

            let st = Command::new(pnpm)
                .current_dir(&docs_dir)
                .args(["run", "build"])
                .status()?;
            if !st.success() {
                return Err(anyhow!("Astro build docs failed"));
            }
            println!("Documentation built successfully.");
            Ok(())
        }
        CiCmd::DocInventory { cmd: sub } => match sub {
            DocInventoryCmd::Generate { output } => {
                let out =
                    output.unwrap_or_else(|| root.join(vox_doc_inventory::DEFAULT_INVENTORY_PATH));
                vox_doc_inventory::generate(&root, &out)?;
                println!("Wrote {}", out.display());
                Ok(())
            }
            DocInventoryCmd::Verify => {
                let committed = root.join(vox_doc_inventory::DEFAULT_INVENTORY_PATH);
                vox_doc_inventory::verify_fresh(&root, &committed)?;
                println!("doc-inventory.json matches generator output (excluding generated_at)");
                Ok(())
            }
        },
        CiCmd::DocsRealityAudit { cmd: sub } => match sub {
            DocsRealityAuditCmd::Verify => vox_cli_ci::docs_reality_audit::run_verify(&root),
            DocsRealityAuditCmd::Metrics { write } => {
                vox_cli_ci::docs_reality_audit::run_metrics(&root, write)
            }
        },
        CiCmd::EvalMatrix { cmd: sub } => match sub {
            EvalMatrixCmd::Verify => eval_matrix::run_verify(&root),
            EvalMatrixCmd::Run { milestone } => {
                eval_matrix::run_executions(&root, milestone.as_deref())
            }
        },
        CiCmd::MensScorecard { cmd: sub } => match sub {
            MensScorecardCmd::Verify { spec } => mens_scorecard::run_verify(&root, &spec),
            MensScorecardCmd::Run { spec, out_dir } => {
                mens_scorecard::run_execute(&root, &spec, out_dir.as_deref()).await
            }
            MensScorecardCmd::Decide { summaries, json } => {
                mens_scorecard::run_decide(&root, &summaries, json)
            }
            MensScorecardCmd::BurnRnd {
                qlora_summary,
                burn_summary,
                json,
            } => mens_scorecard::run_burn_rnd(&root, &qlora_summary, burn_summary.as_deref(), json),
            MensScorecardCmd::IngestTrust { summary } => {
                mens_scorecard::run_ingest_trust(&root, &summary).await
            }
        },
        CiCmd::WorkflowScripts { allowlist } => check_workflow_scripts(&root, &allowlist),
        CiCmd::CommitLint { base } => {
            let violations = vox_cli_ci::commit_lint::run(&root, &base)?;
            if !violations.is_empty() {
                for v in &violations {
                    eprintln!(
                        "ERROR: Commit {} violates policy!\nSummary: {}\nReason: {}\n",
                        v.commit, v.summary, v.reason
                    );
                }
                anyhow::bail!("commit-lint failed with {} violation(s)", violations.len());
            }
            println!("commit-lint passed.");
            Ok(())
        }
        CiCmd::FmtCheck => super::pre_push::check_fmt(&root),
        CiCmd::WorkflowConcurrencyGuard { strict } => {
            vox_cli_ci::workflow_concurrency_guard::run(&root, strict)
        }
        CiCmd::ReleaseDraftGuard => vox_cli_ci::release_draft_guard::run(&root),
        CiCmd::RequiredContextGuard => vox_cli_ci::required_context_guard::run(&root),
        CiCmd::ToolchainWorkflowLint => vox_cli_ci::toolchain_workflow_lint::run(&root),
        CiCmd::NodePnpmSsotGuard => vox_cli_ci::node_pnpm_ssot_guard::run(&root),
        CiCmd::CacheKeyLint => vox_cli_ci::cache_key_lint::run(&root),
        CiCmd::GuiVisualReview { no_ai } => vox_cli_ci::gui_visual_review::run(&root, no_ai),
        CiCmd::GuiVuvSync { check, write } => {
            let count = vox_codegen::gui_vuv_sync::run_gui_vuv_sync(&root, write && !check)?;
            println!("gui-vuv-sync OK ({count} surfaces)");
            Ok(())
        }
        CiCmd::GuiTourParity {
            check,
            write_fingerprint,
            advisory_freshness,
        } => vox_cli_ci::gui_tour_parity::run(
            &root,
            check,
            write_fingerprint,
            if advisory_freshness {
                vox_cli_ci::gui_tour_parity::Freshness::Advisory
            } else {
                vox_cli_ci::gui_tour_parity::Freshness::Strict
            },
        ),
        CiCmd::L10nCheck => {
            let report = crate::l10n_engine::check::run_l10n_check(&root)?;
            if !report.errors.is_empty() {
                for err in &report.errors {
                    eprintln!("l10n-check ERROR: {err}");
                }
                anyhow::bail!("l10n-check failed with {} error(s)", report.errors.len());
            }
            println!(
                "l10n-check OK ({} files, {} entries)",
                report.checked_files, report.checked_entries
            );
            Ok(())
        }
        CiCmd::LineEndings { all, base, autofix } => {
            vox_cli_ci::line_endings::run(&root, all, base, autofix)
        }
        CiCmd::BomCheck => vox_cli_ci::line_endings::check_bom(&root),
        CiCmd::SpokeCheck => run_spoke_check(&root),
        CiCmd::SpokePolicyGuard => run_spoke_policy_guard(&root),
        CiCmd::FreeBinary { target, apply } => vox_cli_ci::free_binary::run(&root, target, apply),
        CiCmd::ParseStatus { write } => parse_status::run(&root, write),
        CiCmd::MeshGate {
            profile,
            isolated_runner,
            windows_isolated_runner,
            gate_build_target_dir,
            gate_log_file,
        } => run_mens_gate(
            &root,
            &profile,
            &MensGateOpts {
                isolated_runner: isolated_runner || windows_isolated_runner,
                gate_build_target_dir,
                gate_log_file,
            },
        ),
        CiCmd::CudaReleaseBuild { log_dir } => run_cuda_release_build(&root, log_dir),
        CiCmd::DetectRulesBench {
            rules,
            fixtures_root,
            min_f1,
            json,
        } => vox_cli_ci::detect_rules_bench::run(&rules, &fixtures_root, min_f1, json),
        CiCmd::ToestubBudget => vox_cli_ci::toestub_budget::run(),
        CiCmd::JsonParseCheck { globs } => vox_cli_ci::parse_check::run_json(&globs),
        CiCmd::YamlParseCheck { globs } => vox_cli_ci::parse_check::run_yaml(&globs),
        CiCmd::VoxParseCheck { globs } => vox_cli_ci::parse_check::run_vox(&globs),
        CiCmd::ToestubSelfApply => run_toestub_self_apply(&root),
        CiCmd::ToestubScoped { roots, mode } => run_toestub_scoped_roots(&root, &roots, mode),
        CiCmd::ScalingAudit { cmd } => scaling_audit::run(&root, cmd),
        CiCmd::CudaFeatures => run_cuda_features(),
        CiCmd::BuildTimings {
            json,
            crates,
            deep,
            persist,
            name,
            profile,
        } => {
            if deep {
                vox_cli_ci::build_timings::bench_build_run(
                    persist.unwrap_or(true),
                    name,
                    Some(profile),
                )
                .await?;
                Ok(())
            } else {
                run_build_timings(&root, json, crates)
            }
        }
        CiCmd::GrammarDrift { emit } => run_grammar_drift(&root, emit),
        CiCmd::GrammarSsotParity => grammar_ssot_parity::run().await,
        CiCmd::SyntaxKCheck { update } => run_syntax_k_v11_check(&root, update),
        CiCmd::PipelineParity => super::pipeline_parity::run(&root).await,
        CiCmd::KComplexityBudget {
            tolerance_percent,
            update,
        } => run_k_complexity_budget(&root, tolerance_percent, update),
        CiCmd::SourceTokenBudget {
            tolerance_percent,
            update,
        } => run_source_token_budget(&root, tolerance_percent, update),
        CiCmd::GrammarExportCheck => run_grammar_export_check(&root),
        CiCmd::CorpusDeclCoverage => run_corpus_decl_coverage(&root),
        CiCmd::RepoGuards => run_repo_guards(&root),
        CiCmd::SecretEnvGuard { all } => run_secret_env_guard(&root, all),
        CiCmd::OperatorEnvGuard { all } => run_operator_env_guard(&root, all),
        CiCmd::SqlSurfaceGuard { all } => run_sql_surface_guard(&root, all),
        CiCmd::QueryAllGuard { all } => run_query_all_guard(&root, all),
        CiCmd::TursoImportGuard { all } => run_turso_import_guard(&root, all),
        CiCmd::DbSchemaCoverage => vox_cli_ci::db_schema_coverage::run(&root),
        CiCmd::PolicyAllowlistParity => super::policy_allowlist_parity::run(&root),
        CiCmd::RowSerdeLint => vox_cli_ci::row_serde_lint::run(&root),
        CiCmd::StringIdLint => vox_cli_ci::string_id_lint::run(&root, false),
        CiCmd::SecretsContracts => run_secrets_contracts(&root),
        CiCmd::SecretsParity => run_secrets_parity(&root),
        CiCmd::SecretsCutoverGates => run_secrets_cutover_gates(&root),
        CiCmd::SecretsCutoverAudit { all } => run_secrets_cutover_audit(&root, all),
        CiCmd::CapabilitySync { write } => super::capability_sync::run(&root, write),
        CiCmd::CapabilitySnapshot => vox_cli_ci::capability_snapshot::run(&root),
        CiCmd::AttentionConfigParity => vox_cli_ci::attention_parity::run(&root),
        CiCmd::CommandCompliance => command_compliance::run(&root),
        CiCmd::CompletionAudit { scan_extra } => completion_quality::run_audit(&root, &scan_extra),
        CiCmd::CompletionGates { mode } => completion_quality::run_gates(&root, mode),
        CiCmd::CompletionIngest {
            report,
            workflow,
            run_kind,
        } => completion_quality::run_ingest(&root, report, &workflow, &run_kind).await,
        CiCmd::RustEcosystemPolicy => {
            let cargo = cargo_bin();
            let st = Command::new(&cargo)
                .current_dir(&root)
                .args([
                    "test",
                    "-p",
                    "vox-compiler",
                    "--test",
                    "rust_ecosystem_support_parity",
                ])
                .status()?;
            if !st.success() {
                // EVALUATE to Err so the wrapper records Fail (no stale Pass).
                Err(anyhow!(
                    "rust ecosystem policy parity failed; run `cargo test -p vox-compiler --test rust_ecosystem_support_parity`"
                ))
            } else {
                println!("rust-ecosystem-policy OK");
                Ok(())
            }
        }
        CiCmd::PythonBridgeParity => {
            let cargo = cargo_bin();
            let st = Command::new(&cargo)
                .current_dir(&root)
                .args([
                    "test",
                    "-p",
                    "vox-compiler",
                    "--test",
                    "python_bridge_parity",
                ])
                .status()?;
            python_bridge_parity_from_status(st)
        }
        CiCmd::PolicySmoke => {
            // Closure so every failure path EVALUATES to Err (flows through `result`),
            // letting the per-gate wrapper record Fail instead of a stale Pass.
            (|| -> Result<()> {
                let cargo = cargo_bin();

                let st = Command::new(&cargo)
                    .current_dir(&root)
                    .args(["check", "-p", "vox-orchestrator"])
                    .status()?;
                if !st.success() {
                    return Err(anyhow!(
                        "policy-smoke failed: `cargo check -p vox-orchestrator` returned non-zero"
                    ));
                }

                command_compliance::run(&root)?;

                let st = Command::new(&cargo)
                    .current_dir(&root)
                    .args([
                        "test",
                        "-p",
                        "vox-compiler",
                        "--test",
                        "rust_ecosystem_support_parity",
                    ])
                    .status()?;
                if !st.success() {
                    return Err(anyhow!(
                        "policy-smoke failed: `cargo test -p vox-compiler --test rust_ecosystem_support_parity` returned non-zero"
                    ));
                }

                println!("policy-smoke OK");
                Ok(())
            })()
        }
        CiCmd::BackendTests => {
            // Closure so the loop's failure path EVALUATES to Err (flows through
            // `result`), letting the wrapper record Fail instead of a stale Pass.
            (|| -> Result<()> {
                let cargo = cargo_bin();
                let suites: &[(&[&str], &str)] = &[
                    (&["test", "-p", "vox-actor-runtime"], "vox-actor-runtime"),
                    (
                        &["test", "-p", "vox-orchestrator", "model_route_policy"],
                        "vox-orchestrator model_route_policy",
                    ),
                    (
                        &["test", "-p", "vox-db", "research_metrics_contract"],
                        "vox-db research_metrics_contract",
                    ),
                    (
                        &["test", "-p", "vox-sql", "--test", "p2_conformance"],
                        "vox-sql p2_conformance",
                    ),
                    (
                        &["test", "-p", "vox-sql", "--test", "p3_introspect_smoke"],
                        "vox-sql p3_introspect_smoke",
                    ),
                    (
                        &["test", "-p", "vox-sql", "--test", "p5_ddl_conformance"],
                        "vox-sql p5_ddl_conformance",
                    ),
                    (
                        &["test", "-p", "vox-sql", "--test", "p5_migrate_smoke"],
                        "vox-sql p5_migrate_smoke",
                    ),
                ];
                for (args, label) in suites {
                    let st = Command::new(&cargo)
                        .current_dir(&root)
                        .args(*args)
                        .status()?;
                    if !st.success() {
                        return Err(anyhow!(
                            "backend-tests failed ({label}); rerun: cargo {}",
                            args.join(" ")
                        ));
                    }
                }
                println!("backend-tests OK");
                Ok(())
            })()
        }
        CiCmd::GuiSmoke => vox_cli_ci::gui_smoke::run(&root),
        CiCmd::CoverageGates {
            summary_json,
            mode,
            config,
        } => coverage_gates::run(summary_json, mode, config),
        CiCmd::CommandSync { write } => command_sync::run(&root, write),
        CiCmd::PmProvenance {
            strict,
            root: provenance_root,
        } => vox_cli_ci::pm_provenance::run(&root, &provenance_root, strict),
        CiCmd::CheckLinks { target } => check_links::run(&root, target.as_deref()),
        CiCmd::CanonicalMapVerify => canonical_docs::run(&root),
        CiCmd::ReleaseBuild {
            target,
            version,
            out_dir,
            package,
        } => release_build::run(&root, &target, version.as_deref(), &out_dir, package),
        CiCmd::ReleaseManifest {
            artifacts_dir,
            checksums,
            out,
            tag,
            commit,
            workspace_version,
            channel,
            validate_only,
            allow_partial,
        } => vox_cli_ci::release_manifest::run(
            &root,
            vox_cli_ci::release_manifest::ReleaseManifestOpts {
                artifacts_dir,
                checksums,
                out,
                tag,
                commit,
                workspace_version,
                channel,
                validate_only,
                allow_partial,
            },
        ),
        CiCmd::ArtifactAudit {
            json,
            include_worktrees,
        } => super::workspace_artifacts::run_audit(&root, json, include_worktrees),
        CiCmd::ArtifactPrune {
            dry_run,
            apply,
            policy,
            include_worktrees,
            remove_stale_worktrees,
            include_dirty_targets,
            incremental_only,
            max_age_days,
        } => super::workspace_artifacts::run_prune(
            &root,
            dry_run,
            apply,
            policy.as_deref(),
            super::workspace_artifacts::WorktreeGcOpts {
                include_worktrees,
                remove_stale_worktrees,
                include_dirty_targets,
                incremental_only,
                max_age_days,
            },
        ),
        CiCmd::BuildBench {
            label,
            write,
            compare,
            repeat,
            ingest,
        } => vox_cli_ci::build_bench::run_build_bench(&root, label, write, compare, repeat, ingest),
        CiCmd::CrateBudget { exit_zero } => {
            vox_cli_ci::crate_budget::run_crate_budget(&root, exit_zero)
        }
        CiCmd::CrateBuildMapParity { write } => {
            vox_cli_ci::crate_build_map_parity::run_crate_build_map_parity(&root, write)
        }
        CiCmd::FanInBudget { exit_zero } => {
            vox_cli_ci::fan_in_budget::run_fan_in_budget(&root, exit_zero)
        }
        CiCmd::CrateEdges { tighten } => vox_cli_ci::crate_edges::run(&root, tighten),
        CiCmd::DepCycles {
            deny_new,
            allowlist,
        } => vox_cli_ci::dep_cycles::run_dep_cycles(&root, deny_new, allowlist.as_deref()),
        CiCmd::AffectedCrates {
            changed,
            graph,
            regen,
            out,
            check,
            github_output,
            shards,
            exclude,
            narrow,
            shadow_plan_out,
            shadow_ran,
            shadow_junit,
            shadow_plan,
            shadow_job_status,
        } => {
            let mut args: Vec<String> = vec![];
            if let Some(n) = shards {
                args.push("--shards".into());
                args.push(n.to_string());
            }
            for e in exclude {
                args.push("--exclude".into());
                args.push(e);
            }
            if narrow {
                args.push("--narrow".into());
            }
            if regen {
                args.push("--regen".into());
            }
            if check {
                args.push("--check".into());
            }
            if let Some(p) = changed {
                args.push("--changed".into());
                args.push(p);
            }
            if let Some(p) = graph {
                args.push("--graph".into());
                args.push(p);
            }
            if let Some(p) = out {
                args.push("--out".into());
                args.push(p);
            }
            if let Some(p) = github_output {
                args.push("--github-output".into());
                args.push(p);
            }
            for (flag, value) in [
                ("--shadow-plan-out", shadow_plan_out),
                ("--shadow-ran", shadow_ran),
                ("--shadow-junit", shadow_junit),
                ("--shadow-plan", shadow_plan),
                ("--shadow-job-status", shadow_job_status),
            ] {
                if let Some(v) = value {
                    args.push(flag.into());
                    args.push(v);
                }
            }
            let code = vox_cli_ci::affected_cmd::run_affected_cmd(&args);
            if code == 0 {
                Ok(())
            } else {
                Err(anyhow!("affected-crates exited with code {code}"))
            }
        }
        CiCmd::HitEverySurface {
            base,
            paths,
            strict,
        } => vox_cli_ci::hit_every_surface::run(
            &root,
            vox_cli_ci::hit_every_surface::HitEverySurfaceArgs {
                base,
                paths,
                strict,
            },
        ),
        CiCmd::SuppressionReviewGate {
            base,
            paths,
            strict,
        } => vox_cli_ci::suppression_review_gate::run(
            &root,
            vox_cli_ci::suppression_review_gate::SuppressionReviewArgs {
                base,
                paths,
                strict,
            },
        ),
        CiCmd::EvidenceAssetBan { allowlist, paths } => vox_cli_ci::evidence_asset_ban::run(
            &root,
            vox_cli_ci::evidence_asset_ban::EvidenceAssetBanArgs { allowlist, paths },
        ),
        CiCmd::LlmsVerified { write } => vox_cli_ci::llms_verified::run(&root, write),
        CiCmd::ReadmeAssets => vox_cli_ci::readme_assets::run(&root),
        CiCmd::KnipGui { check } => vox_cli_ci::knip_gui::run(&root, check),
        CiCmd::TransferBudgetReport {
            write,
            out,
            check,
            baseline,
            sample_json,
            measure,
        } => vox_cli_ci::transfer_budget_report::run(
            &root,
            vox_cli_ci::transfer_budget_report::TransferBudgetArgs {
                write,
                out,
                check,
                baseline,
                sample_json,
                measure,
            },
        ),
        CiCmd::VouchedParse { path } => vox_cli_ci::vouched_parse::run(
            &root,
            vox_cli_ci::vouched_parse::VouchedParseArgs { path },
        ),
        CiCmd::PreviewTrustAudit {
            allowlist,
            workflows_dir,
        } => vox_cli_ci::preview_trust_audit::run(
            &root,
            vox_cli_ci::preview_trust_audit::PreviewTrustArgs {
                allowlist,
                workflows_dir,
            },
        ),
        CiCmd::CiChanges {
            base,
            paths,
            github_output,
        } => vox_cli_ci::ci_changes::run(
            &root,
            vox_cli_ci::ci_changes::CiChangesArgs {
                base,
                paths,
                github_output,
            },
        ),
        CiCmd::DomTestEnvBan { advisory } => vox_cli_ci::dom_test_env_ban::run(
            &root,
            vox_cli_ci::dom_test_env_ban::DomTestEnvBanArgs { advisory },
        ),
        CiCmd::CheckChanged {
            base,
            dry_run,
            changed,
        } => super::pre_push::run_check_changed(&root, &base, changed.as_deref(), dry_run),
        CiCmd::Status { hook, changed_only } => {
            super::status::run(super::status::StatusArgs { hook, changed_only })
        }
        CiCmd::JobTimings {
            run_id,
            threshold_mins,
            limit,
            json,
            annotate,
            strict,
            report,
            since,
            until,
            commits_since,
            commits_ref,
            data_ref,
        } => {
            if report {
                vox_cli_ci::job_timings::run_report(
                    &root,
                    &since.unwrap_or_default(),
                    &until.unwrap_or_default(),
                    commits_since.as_deref(),
                    &commits_ref,
                    &data_ref,
                    json,
                )
            } else {
                vox_cli_ci::job_timings::run(run_id, threshold_mins, limit, json, annotate, strict)
            }
        }
        CiCmd::NomenclatureGuard { json } => vox_cli_ci::nomenclature_guard::run(&root, json),
        CiCmd::RetiredSymbolCheck => retired_symbol_check::run(&root),
        CiCmd::SyncIgnoreFiles { verify } => vox_cli_ci::sync_ignore_files::run(&root, verify),
        CiCmd::KillStuckTests { what_if } => vox_cli_ci::kill_stuck_tests::run(&root, what_if),
        CiCmd::InstallHooks => vox_cli_ci::install_hooks::run(&root),
        CiCmd::ScriptHygiene { retired_check } => run_script_hygiene(&root, retired_check),
        CiCmd::DeterminismAudit => determinism_audit::run(&root),
        CiCmd::DepSprawl { cap } => vox_cli_ci::dep_sprawl::run(&root, cap),
        CiCmd::DoctestMd { paths, strict } => doctest_md::run(paths, strict),
        CiCmd::TestInventory {
            json,
            output,
            markdown,
            check,
        } => vox_cli_ci::test_inventory::run(
            &root,
            vox_cli_ci::test_inventory::TestInventoryOpts {
                json_stdout: json,
                output,
                markdown,
                check,
            },
        ),
        CiCmd::SafetyInventory {
            json,
            output,
            check,
        } => vox_cli_ci::safety_inventory::run(
            &root,
            vox_cli_ci::safety_inventory::SafetyInventoryOpts {
                json_stdout: json,
                output,
                check,
            },
        ),
        CiCmd::TestRuntimeReport {
            junit,
            json,
            markdown,
            top,
            fail_over_ms,
            fail_retry_count,
        } => vox_cli_ci::test_runtime_report::run(
            &root,
            vox_cli_ci::test_runtime_report::TestRuntimeReportOpts {
                junit,
                json,
                markdown,
                top,
                fail_over_ms,
                fail_retry_candidates: fail_retry_count,
            },
        ),
        CiCmd::IgnoredTestAge {
            mode,
            inventory,
            json,
        } => vox_cli_ci::test_governance::run_ignored_test_age(&root, mode, inventory, json),
        CiCmd::FlakeBudget {
            mode,
            report_json,
            junit,
            top,
            max_candidates,
            json,
        } => vox_cli_ci::test_governance::run_flake_budget(
            &root,
            mode,
            report_json,
            junit,
            top,
            max_candidates,
            json,
        ),
        CiCmd::RuntimeRegress {
            mode,
            current,
            baseline,
            percent,
            absolute_ms,
            json,
        } => vox_cli_ci::test_governance::run_runtime_regress(
            mode,
            current,
            baseline,
            percent,
            absolute_ms,
            json,
        ),
        CiCmd::DeployStatus { write_to } => vox_cli_ci::deploy_status::run(write_to).await,
        CiCmd::GeneratePluginCatalogDocs {
            catalog_out,
            bundles_out,
            check,
        } => vox_cli_ci::generate_plugin_catalog_docs::run(catalog_out, bundles_out, check),
        CiCmd::PluginCatalogParity => vox_cli_ci::plugin_catalog_parity::run(),
        CiCmd::NoTauriInCore => vox_cli_ci::no_tauri_in_core::run(&root),
        CiCmd::NoPluginCdylibAsCompileDep => {
            vox_cli_ci::no_plugin_cdylib_as_compile_dep::run(&root)
        }
        CiCmd::PluginDepBoundary => vox_cli_ci::plugin_dep_boundary::run(&root),
        CiCmd::PluginAbiParity { build } => vox_cli_ci::plugin_abi_parity::run(build),
        CiCmd::ProfileParity => super::profile_parity::run(),
        CiCmd::PluginSurfaceSync { write } => vox_cli_ci::plugin_surface::run(&root, write),
        CiCmd::PluginCatalogSync { write } => vox_cli_ci::plugin_catalog_sync::run(&root, write),
        CiCmd::PluginSkillParity { write } => vox_cli_ci::plugin_skill_parity::run(write),
        CiCmd::AgentSkillsCompliance => vox_cli_ci::agentskills_compliance::run(),
        CiCmd::McpVoxSurfaceParity => vox_cli_ci::mcp_vox_surface_parity::run(),
        CiCmd::CoolifyEval { cmd } => vox_cli_ci::coolify_eval::run(cmd).await,
        CiCmd::WatchRun {
            sha,
            timeout_secs,
            advisory,
            failures_only,
        } => {
            vox_cli_ci::watch_run::run(vox_cli_ci::watch_run::WatchRunArgs {
                sha,
                timeout_secs,
                advisory,
                failures_only,
            })
            .await
        }
        CiCmd::ToolchainSsot => vox_cli_ci::toolchain_ssot::run(&root),
        CiCmd::PublishDryRun => vox_cli_ci::publish_dry_run::run(&root),
        CiCmd::StandaloneSovereignty => {
            let report = vox_repository::verify_standalone_sovereignty(&root)
                .map_err(|e| anyhow::anyhow!(e))?;
            if !report.is_sovereign {
                anyhow::bail!(
                    "standalone-sovereignty failed: {}",
                    report.violations.join("; ")
                );
            }
            println!(
                "standalone-sovereignty OK (default-members={:?}, no vox-ops dep, offline-safe telemetry, self-contained vox-gui & docs-astro)",
                report.default_members
            );
            Ok(())
        }
        CiCmd::CrossRepoParity { sync } => {
            if sync {
                let sync_summary = vox_repository::sync_federated_satellites(&root)
                    .map_err(|e| anyhow::anyhow!(e))?;
                println!(
                    "cross-repo-parity --sync: synchronized {} file(s) across {:?} ({} checked)",
                    sync_summary.files_copied,
                    sync_summary.present_repositories,
                    sync_summary.files_checked
                );
            }
            let report = vox_repository::verify_cross_repo_contract_parity(&root)
                .map_err(|e| anyhow::anyhow!(e))?;
            if !report.in_parity {
                for drift in &report.drifts {
                    eprintln!(
                        "  DRIFT: {} ({}={} vs {}={})",
                        drift.relative_contract_path,
                        drift.repo_a,
                        drift.repo_a_blake3.get(..8).unwrap_or(&drift.repo_a_blake3),
                        drift.repo_b,
                        drift.repo_b_blake3.get(..8).unwrap_or(&drift.repo_b_blake3)
                    );
                }
                anyhow::bail!(
                    "cross-repo-parity failed: {} drift(s) detected (run `vox ci cross-repo-parity --sync` to synchronize satellites)",
                    report.drifts.len()
                );
            }
            println!(
                "cross-repo-parity OK ({}/{} present repositories, {} shared contract file(s) verified, skipped optional: {:?})",
                report.present_repositories,
                report.total_repositories,
                report.verified_contracts_count,
                report.skipped_optional_repositories
            );
            Ok(())
        }
        CiCmd::FederatedSymbolGraph => {
            let summary = vox_repository::refresh_federated_symbol_graph(&root)
                .map_err(|e| anyhow::anyhow!(e))?;
            println!(
                "federated-symbol-graph OK (indexed: {:?}, skipped optional: {:?}, nodes: {}, cross-repo edges: {})",
                summary.repositories_indexed,
                summary.skipped_repositories,
                summary.total_nodes,
                summary.total_edges
            );
            Ok(())
        }
    };

    // Record the gate's pass/fail into the per-branch status store (best-effort:
    // a status-write failure must never fail the gate). `ran_at` is stamped here
    // (the single non-deterministic seam) so the writer/merge stay pure.
    if let Some(id) = gate_id {
        if std::env::var("VOX_NO_POLICY_STATUS").is_err() {
            use vox_cli_ci::cli_contracts::GateStatusWriter;
            let providers = super::providers::VoxCliProviders;
            let duration_ms = started.elapsed().as_millis() as u64;
            let policy_result = gate_status_result(id, result.is_ok(), duration_ms);
            let branch = providers.current_branch(&root);
            let commit = providers.head_commit(&root);
            let ran_at = chrono::Utc::now().to_rfc3339();
            let _ = providers.write_results(&root, &branch, &commit, &ran_at, vec![policy_result]);
        }
    }

    result
}

fn python_bridge_parity_from_status(status: std::process::ExitStatus) -> Result<()> {
    if status.success() {
        println!("python-bridge-parity OK");
        Ok(())
    } else {
        Err(anyhow!(
            "python bridge parity failed; run `cargo test -p vox-compiler --test python_bridge_parity`"
        ))
    }
}

const AUTO_APPLY_PROPOSAL_STATUS: &str = "approved";
const AUTO_APPLY_PAGE_LIMIT: i64 = 50;

fn auto_apply_page_limit_notice(fetched_len: usize) -> Option<String> {
    if fetched_len >= AUTO_APPLY_PAGE_LIMIT as usize {
        Some(format!(
            "notice: auto_apply_approved_heal_proposals reached the page limit ({AUTO_APPLY_PAGE_LIMIT}); re-run `vox ci wiki-sync --auto-apply` to apply any remaining approved proposals."
        ))
    } else {
        None
    }
}

fn daemon_wiki_heal_list_payload(root_str: &str, repository_id: &str) -> serde_json::Value {
    serde_json::json!({
        "action": "wiki_heal_list",
        "path": root_str,
        "repository_id": repository_id,
        "status": AUTO_APPLY_PROPOSAL_STATUS,
    })
}

fn is_approved_proposal_json(row: &serde_json::Value) -> bool {
    row.get("status").and_then(|v| v.as_str()) == Some(AUTO_APPLY_PROPOSAL_STATUS)
}

async fn auto_apply_approved_heal_proposals(
    db: &vox_db::VoxDb,
    repository_id: &str,
    target_root: &std::path::Path,
) -> Result<usize> {
    let approved = db
        .kb_heal_proposals_list(
            Some(repository_id),
            Some(AUTO_APPLY_PROPOSAL_STATUS),
            AUTO_APPLY_PAGE_LIMIT,
        )
        .await?;
    if let Some(notice) = auto_apply_page_limit_notice(approved.len()) {
        eprintln!("{notice}");
    }
    let mut count = 0usize;
    for row in approved {
        if row.status != AUTO_APPLY_PROPOSAL_STATUS {
            continue;
        }
        let _ = vox_search::promotion::apply_staged_heal_proposal(
            db,
            target_root,
            &row.id,
            "ci-auto-apply",
            Some("Auto-applied approved Tier-2 proposal"),
        )
        .await?;
        count += 1;
    }
    Ok(count)
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct CanonicalWikiSyncReport {
    pub hub_count: usize,
    pub hubs: Vec<String>,
    pub repaired_anchor_pages: Vec<String>,
    pub inplace: vox_doc_pipeline::pipeline::openwiki_inplace::CanonicalAutoSyncReport,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Run canonical Vox wiki sync: validate canonical `openwiki:auto` marker syntax before any
/// on-disk mutation, run shifted-anchor check/heal (errors propagated, non-strict range warnings
/// surfaced), generate subsystem hubs (`docs/src/architecture/subsystems/*.generated.md`), and
/// synchronize in-place `docs/src/` `openwiki:auto` regions (never creating `docs/src/openwiki/`
/// or `docs/wiki/`).
pub(crate) fn run_canonical_wiki_sync(
    target_root: &std::path::Path,
    write: bool,
    since_commit: Option<&str>,
    strict: bool,
) -> Result<CanonicalWikiSyncReport> {
    let mut warnings = Vec::new();
    let changed_sources = if let Some(sha) = since_commit {
        match vox_doc_pipeline::pipeline::openwiki_heal::resolve_git_changed_files_since(
            target_root,
            sha,
            strict,
        )
        .map_err(|e| anyhow!(e))?
        {
            vox_doc_pipeline::pipeline::openwiki_heal::GitRangeResolution::Skipped { warning } => {
                warnings.push(warning);
                Vec::new()
            }
            vox_doc_pipeline::pipeline::openwiki_heal::GitRangeResolution::Files(files) => files,
        }
    } else {
        run_body_helpers::ssot_drift::git_modified_non_doc_sources(target_root)
    };

    let has_non_doc_source = changed_sources.iter().any(|f| {
        let trimmed = f.trim().replace('\\', "/");
        !trimmed.is_empty()
            && !trimmed.starts_with("docs/")
            && !trimmed.starts_with(".planning/")
            && !trimmed.ends_with(".md")
            && !trimmed.ends_with(".mdx")
    });
    // Preflight canonical marker syntax before mutating shifted anchors or hubs on disk so a
    // malformed marker never leaves partial edits behind. `None` lets `sync_canonical_docs_auto_regions`
    // lazily extract a snapshot only when a page uses a polyglot region, and lets
    // `check_or_heal_git_diff_anchors_with_snapshot` extract only `changed_sources`.
    let inplace_preflight =
        vox_doc_pipeline::pipeline::openwiki_inplace::sync_canonical_docs_auto_regions_with_snapshot(
            target_root,
            None,
            false,
        );
    if let Err(ref err) = inplace_preflight
        && err.is_marker_syntax_error()
    {
        return Err(anyhow!(err.to_string()));
    }

    let repaired_anchor_pages = if has_non_doc_source {
        vox_doc_pipeline::pipeline::openwiki_heal::check_or_heal_git_diff_anchors_with_snapshot(
            target_root,
            &changed_sources,
            None,
            strict,
            write,
            None,
        )
        .map_err(|e| anyhow!(e))?
    } else {
        Vec::new()
    };

    let hubs = vox_doc_pipeline::pipeline::openwiki::generate_subsystem_hubs(target_root, write)
        .map_err(|e| anyhow!(e))?;
    let inplace = if write {
        vox_doc_pipeline::pipeline::openwiki_inplace::sync_canonical_docs_auto_regions_with_snapshot(
            target_root,
            None,
            true,
        )
        .map_err(|e| anyhow!(e))?
    } else {
        inplace_preflight.map_err(|e| anyhow!(e))?
    };

    Ok(CanonicalWikiSyncReport {
        hub_count: hubs.len(),
        hubs,
        repaired_anchor_pages,
        inplace,
        warnings,
    })
}

/// Pure mapping from a tracked gate's `Ok`/`Err` outcome to the `PolicyResult`
/// recorded in the per-branch status store. Extracted so the honesty-critical
/// "failure ⇒ Fail" contract is unit-testable without invoking a real gate:
/// `ok == false` MUST yield `RunStatus::Fail` so a failing gate overwrites a
/// stale `Pass` rather than silently staying green.
fn gate_status_result(id: &str, ok: bool, duration_ms: u64) -> vox_config::PolicyResult {
    let status = if ok {
        vox_config::RunStatus::Pass
    } else {
        vox_config::RunStatus::Fail
    };
    vox_config::PolicyResult {
        id: id.to_string(),
        status,
        hits: vec![],
        duration_ms,
    }
}

#[cfg(test)]
mod gate_status_tests {
    use super::{gate_status_result, should_enforce_freshness};
    use vox_cli_ci::cmd_enums::CiCmd;
    use vox_config::RunStatus;

    #[test]
    fn err_outcome_records_fail_not_stale_pass() {
        let r = gate_status_result("ci-gate/ci.check-summary-drift", false, 5);
        assert_eq!(r.status, RunStatus::Fail);
        assert_eq!(r.id, "ci-gate/ci.check-summary-drift");
    }

    #[test]
    fn ok_outcome_records_pass() {
        let r = gate_status_result("ci-gate/ci.backend-tests", true, 5);
        assert_eq!(r.status, RunStatus::Pass);
    }

    /// End-to-end via the real writer: a tracked gate that was previously `Pass`
    /// must show `Fail` after a failing run (merge-by-id must not keep it green).
    #[test]
    fn failing_gate_overwrites_prior_pass_in_store() {
        use crate::commands::policy::status_writer::write_results;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let branch = "sad-euler-31d645";
        let id = "ci-gate/ci.check-summary-drift";

        // Seed a stale Pass.
        write_results(
            root,
            branch,
            "deadbeef",
            "2026-06-06T00:00:00Z",
            vec![gate_status_result(id, true, 1)],
        )
        .unwrap();
        let prior = vox_config::load_status(root, branch).unwrap().unwrap();
        assert_eq!(
            prior.results.iter().find(|r| r.id == id).unwrap().status,
            RunStatus::Pass
        );

        // Now the gate fails.
        write_results(
            root,
            branch,
            "deadbeef",
            "2026-06-06T01:00:00Z",
            vec![gate_status_result(id, false, 1)],
        )
        .unwrap();
        let after = vox_config::load_status(root, branch).unwrap().unwrap();
        assert_eq!(
            after.results.iter().find(|r| r.id == id).unwrap().status,
            RunStatus::Fail,
            "failing tracked gate must overwrite stale Pass with Fail"
        );
    }

    fn exit_status(code: u8) -> std::process::ExitStatus {
        let script = format!("exit {code}");
        let mut command = if cfg!(windows) {
            let mut command = std::process::Command::new("cmd");
            command.args(["/C", &script]);
            command
        } else {
            let mut command = std::process::Command::new("sh");
            command.args(["-c", &script]);
            command
        };
        command
            .status()
            .unwrap_or_else(|err| panic!("spawn status helper: {err}"))
    }

    #[test]
    fn python_bridge_parity_nonzero_status_is_err() {
        let failed = exit_status(1);
        assert!(
            super::python_bridge_parity_from_status(failed).is_err(),
            "a non-zero cargo status must return Err"
        );
        let ok = exit_status(0);
        assert!(
            super::python_bridge_parity_from_status(ok).is_ok(),
            "a zero cargo status must return Ok"
        );
    }

    #[test]
    fn freshness_exempts_advice_but_guards_enforce() {
        // An agent with a day-old binary must still get its checks; CI has the last word.
        assert!(!should_enforce_freshness(&CiCmd::CheckChanged {
            base: "origin/main".into(),
            dry_run: false,
            changed: None
        }));
        // Hook modes run with `|| true`; a stale-binary refusal here would silently
        // and permanently stop CI status from reaching an agent — must stay exempt.
        assert!(!should_enforce_freshness(&CiCmd::Status {
            hook: true,
            changed_only: false
        }));
        // ArtifactAudit is read-only (no delete, no guard verdict) and joins the
        // exemption; ArtifactPrune deletes and must stay gated.
        assert!(!should_enforce_freshness(&CiCmd::ArtifactAudit {
            json: false,
            include_worktrees: false
        }));
        assert!(!should_enforce_freshness(&CiCmd::ArtifactAudit {
            json: true,
            include_worktrees: true
        }));
        assert!(should_enforce_freshness(&CiCmd::ArtifactPrune {
            dry_run: true,
            apply: false,
            policy: None,
            include_worktrees: false,
            remove_stale_worktrees: false,
            include_dirty_targets: false,
            incremental_only: false,
            max_age_days: None,
        }));
        // Real guard verdicts still require freshness.
        assert!(should_enforce_freshness(&CiCmd::SsotDrift));
        assert!(should_enforce_freshness(&CiCmd::RepoGuards));
    }

    #[tokio::test]
    async fn wiki_sync_auto_apply_skips_pending_and_applies_only_approved_proposals() {
        use vox_search::kb_staleness::MechanicalEvidenceInput;
        use vox_search::promotion::{StageHealProposalInput, stage_verified_prose_heal_proposal};

        assert_eq!(super::AUTO_APPLY_PROPOSAL_STATUS, "approved");
        let ipc_payload = super::daemon_wiki_heal_list_payload("/tmp/repo", "repo-1");
        assert_eq!(
            ipc_payload.get("status").and_then(|v| v.as_str()),
            Some("approved")
        );
        assert!(super::is_approved_proposal_json(&serde_json::json!({
            "id": "p-approved",
            "status": "approved"
        })));
        assert!(!super::is_approved_proposal_json(&serde_json::json!({
            "id": "p-pending",
            "status": "pending"
        })));

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("docs/src")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/auth.rs"), "pub fn verify() {}\n").unwrap();

        let orig_a = "---\ntitle: \"A\"\n---\n# A\n\n<!-- kb:summary -->\nDo not allow empty 30s tokens when calling `verify`.\n<!-- /kb:summary -->\n";
        let orig_b = "---\ntitle: \"B\"\n---\n# B\n\n<!-- kb:summary -->\nDo not allow empty 30s tokens when calling `verify`.\n<!-- /kb:summary -->\n";
        std::fs::write(root.join("docs/src/a.md"), orig_a).unwrap();
        std::fs::write(root.join("docs/src/b.md"), orig_b).unwrap();

        let db = vox_db::VoxDb::open_memory().await.unwrap();
        let make_input = |id: &str, doc_path: &str| {
            let mut mech = MechanicalEvidenceInput {
                doc_path: doc_path.into(),
                ..Default::default()
            };
            mech.referenced_symbols.push("verify".into());
            mech.resolved_graph_symbols.insert("verify".into());
            StageHealProposalInput {
                proposal_id: id.into(),
                repository_id: "repo-1".into(),
                doc_path: doc_path.into(),
                summary_claim_rewrite: Some(
                    "Tokens must not expire before 30s and are verified by `verify` [auth](src/auth.rs#L1-L1)."
                        .into(),
                ),
                prose_note: None,
                evidence_citations: vec!["[src/auth.rs:L1-L1]".into()],
                mechanical_input: mech,
                has_mechanical_anchors: true,
                llm_config: None,
                section_target: None,
                four_gate_verdict: None,
                require_four_gates: false,
            }
        };

        stage_verified_prose_heal_proposal(&db, root, make_input("p-pending", "docs/src/a.md"))
            .await
            .expect("stage p-pending");
        stage_verified_prose_heal_proposal(&db, root, make_input("p-approved", "docs/src/b.md"))
            .await
            .expect("stage p-approved");
        assert!(
            db.kb_heal_proposal_update_status("p-approved", "approved", Some("human"), Some("ok"))
                .await
                .unwrap()
        );

        let count = super::auto_apply_approved_heal_proposals(&db, "repo-1", root)
            .await
            .unwrap();
        assert_eq!(count, 1);

        assert_eq!(
            std::fs::read_to_string(root.join("docs/src/a.md")).unwrap(),
            orig_a,
            "pending proposal must not be applied"
        );
        assert_eq!(
            db.kb_heal_proposal_get("p-pending")
                .await
                .unwrap()
                .unwrap()
                .status,
            "pending"
        );
        assert_ne!(
            std::fs::read_to_string(root.join("docs/src/b.md")).unwrap(),
            orig_b,
            "approved proposal must be applied"
        );
        assert_eq!(
            db.kb_heal_proposal_get("p-approved")
                .await
                .unwrap()
                .unwrap()
                .status,
            "applied"
        );
        assert!(super::auto_apply_page_limit_notice(49).is_none());
        let notice = super::auto_apply_page_limit_notice(50).expect("page limit notice");
        assert!(notice.contains("50"), "{notice}");
    }

    #[test]
    fn canonical_wiki_sync_runs_hubs_and_inplace_regions_and_propagates_anchor_and_marker_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
        std::fs::create_dir_all(root.join("crates/demo/src")).unwrap();

        let git = |args: &[&str]| -> String {
            // vox-arch-check: allow git-exec — isolated tempdir test fixture git repo setup.
            let mut cmd = std::process::Command::new("git");
            for (k, _) in std::env::vars() {
                if k.starts_with("GIT_") {
                    cmd.env_remove(k);
                }
            }
            let out = cmd
                .current_dir(root)
                .args(args)
                .output()
                .expect("spawn git");
            assert!(
                out.status.success(),
                "git {:?} failed:\nstdout: {}\nstderr: {}",
                args,
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        git(&["init"]);
        git(&["config", "user.email", "test@vox.dev"]);
        git(&["config", "user.name", "test"]);
        git(&["config", "commit.gpgsign", "false"]);

        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/demo\"]\nresolver = \"2\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/architecture/layers.toml"),
            "[crates]\ndemo = { layer = 0, kind = \"library\" }\n",
        )
        .unwrap();
        std::fs::write(
            root.join("crates/demo/Cargo.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("crates/demo/src/lib.rs"),
            "/// Demo helper.\npub fn alpha_fn() -> u32 {\n    42\n}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/architecture/where-things-live.md"),
            "# Where Things Live\n\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\nstale\n<!-- openwiki:auto:end -->\n\nSee `alpha_fn` ([crates/demo/src/lib.rs:L2-L4]).\n",
        )
        .unwrap();

        git(&["add", "-A"]);
        git(&["commit", "-m", "c1"]);
        let c1 = git(&["rev-parse", "HEAD"]);

        // Shift crates/demo/src/lib.rs by 5 comment lines -> alpha_fn moves from L2-L4 to L7-L9
        std::fs::write(
            root.join("crates/demo/src/lib.rs"),
            "// header 1\n// header 2\n// header 3\n// header 4\n// header 5\n/// Demo helper.\npub fn alpha_fn() -> u32 {\n    42\n}\n",
        )
        .unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-m", "c2"]);

        // 1. Read-only check must propagate shifted-anchor / stale-region errors
        let check_res = super::run_canonical_wiki_sync(root, false, Some(&c1), true);
        assert!(
            check_res.is_err(),
            "expected shifted-anchor / stale-region error in read-only mode, got Ok: {check_res:?}"
        );

        // 2. Write mode writes all 7 subsystem hubs, updates where-things-live.md in-place,
        // and creates neither docs/wiki/ nor docs/src/openwiki/
        let sync_report = super::run_canonical_wiki_sync(root, true, Some(&c1), true)
            .expect("canonical wiki sync write must succeed");
        assert_eq!(sync_report.hub_count, 7, "expected 7 subsystem hub files");
        assert!(sync_report.warnings.is_empty(), "{sync_report:?}");
        assert_eq!(
            sync_report.repaired_anchor_pages,
            vec!["docs/src/architecture/where-things-live.md".to_string()]
        );
        for slug in [
            "l0-pure-types",
            "l1-primitives",
            "l2-domain-libs",
            "l3-heavy-runtimes",
            "l4-plugins-surfaces",
            "l5-binaries",
            "index",
        ] {
            assert!(
                root.join(format!(
                    "docs/src/architecture/subsystems/{slug}.generated.md"
                ))
                .is_file(),
                "missing subsystem hub {slug}.generated.md"
            );
        }
        assert!(
            sync_report
                .inplace
                .updated_files
                .iter()
                .any(|p| p == "docs/src/architecture/where-things-live.md"),
            "expected where-things-live.md in updated_files: {:?}",
            sync_report.inplace
        );
        let updated_doc =
            std::fs::read_to_string(root.join("docs/src/architecture/where-things-live.md"))
                .unwrap();
        assert!(
            !updated_doc.contains("\nstale\n"),
            "stale auto-region body must be replaced: {updated_doc}"
        );
        assert!(
            updated_doc.contains("l0-pure-types.generated.md"),
            "workspace-layer-summary must link subsystem hubs: {updated_doc}"
        );
        assert!(
            updated_doc.contains("[crates/demo/src/lib.rs:L7-L9]"),
            "shifted anchor must be repaired to L7-L9: {updated_doc}"
        );
        assert!(
            !root.join("docs/wiki").exists(),
            "canonical sync must not create docs/wiki/"
        );
        assert!(
            !root.join("docs/src/openwiki").exists(),
            "canonical sync must not create docs/src/openwiki/"
        );

        // 3. Non-strict absent `--since-commit` surfaces warning in report and serializes cleanly to JSON
        let absent_sha = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef";
        let skipped_rep = super::run_canonical_wiki_sync(root, false, Some(absent_sha), false)
            .expect("non-strict absent since_commit should warn and succeed on clean docs");
        assert!(
            !skipped_rep.warnings.is_empty(),
            "expected skipped range warning: {skipped_rep:?}"
        );
        let json_val = serde_json::to_value(&skipped_rep).expect("serialize canonical report");
        assert_eq!(json_val["hub_count"], 7);
        assert!(json_val["inplace"].is_object());
        assert!(
            json_val["warnings"]
                .as_array()
                .is_some_and(|w| !w.is_empty()),
            "expected warnings in JSON output: {json_val}"
        );

        // 4. Malformed / unclosed marker must fail loudly BEFORE mutating shifted anchors on disk
        let shifted_before = updated_doc.replace(
            "[crates/demo/src/lib.rs:L7-L9]",
            "[crates/demo/src/lib.rs:L2-L4]",
        );
        std::fs::write(
            root.join("docs/src/architecture/where-things-live.md"),
            &shifted_before,
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/architecture/broken.md"),
            "# Broken\n\n<!-- openwiki:auto:start id=\"workspace-layer-summary\" -->\n",
        )
        .unwrap();
        let broken_err = super::run_canonical_wiki_sync(root, true, Some(&c1), true)
            .expect_err("unclosed marker must fail");
        let broken_msg = format!("{broken_err:#}");
        assert!(
            broken_msg.contains("docs/src/architecture/broken.md"),
            "expected error naming docs/src/architecture/broken.md, got: {broken_msg}"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("docs/src/architecture/where-things-live.md"))
                .unwrap(),
            shifted_before,
            "malformed marker preflight must prevent partial shifted-anchor writes on disk"
        );
    }
}
