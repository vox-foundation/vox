#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod config;
mod drive;
mod remote;

/// `tauri::generate_handler!` plus the (root, module, command) table the remote-mode gate needs.
macro_rules! axis_invoke_handler {
    ($($root:ident :: $module:ident :: $cmd:ident),* $(,)?) => {{
        const COMMAND_MODULES: &remote::gate::CommandTable =
            &[$((stringify!($root), stringify!($module), stringify!($cmd))),*];
        let inner = remote::gate::typed_handler(tauri::generate_handler![$($root::$module::$cmd),*]);
        move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
            remote::gate::gate_invoke(COMMAND_MODULES, invoke, &inner)
        }
    }};
}

use commands::app_state::GuiState;
use std::sync::Mutex;
use tauri::{Manager, RunEvent};

#[tokio::main]
async fn main() {
    // Backend log stream → stderr. `try_init` is a no-op if a subscriber is already installed by
    // a dependency, so this never panics. Tune verbosity with RUST_LOG (default: info + GUI debug).
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,vox_gui=debug".into()),
        )
        .with_writer(std::io::stderr)
        .try_init();

    // Whisper STT reaches vox-plugin-speech through the plugin host (loaded lazily on first use).
    commands::speech_plugin_backend::register();

    let args: Vec<String> = std::env::args().collect();
    let is_headless_or_manifest = args
        .iter()
        .any(|arg| arg == "--drive-headless" || arg == "--print-action-manifest-json");
    if !is_headless_or_manifest {
        vox_telemetry::config::activate_surface_telemetry("axis_gui");
        let spool_root = vox_telemetry_otlp::spool::canonical_spool_root();
        let spool_sink = std::sync::Arc::new(vox_telemetry_otlp::spool::SpoolSink::new(
            spool_root.clone(),
            "axis_gui",
        ));
        let composite =
            std::sync::Arc::new(vox_telemetry::CompositeRecorder::new(vec![spool_sink]));
        vox_telemetry::set_global_recorder(composite);

        struct AxisSpoolDrainer(std::path::PathBuf);
        #[async_trait::async_trait]
        impl vox_orchestrator::orch_daemon::autonomic_worker::SpoolDrainer for AxisSpoolDrainer {
            async fn drain_once(&self) -> anyhow::Result<usize> {
                vox_telemetry_otlp::upload::upload_pending_otlp_auto(&self.0)
                    .await
                    .map_err(anyhow::Error::from)
            }
        }
        vox_orchestrator::orch_daemon::autonomic_worker::register_global_spool_drainer(
            std::sync::Arc::new(AxisSpoolDrainer(spool_root)),
        );
    }
    if args.iter().any(|arg| arg == "--drive-headless") {
        if let Err(err) = drive::headless::run_stdio() {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|arg| arg == "--print-action-manifest-json") {
        match commands::action_manifest::build_action_manifest()
            .map_err(|e| e.to_string())
            .and_then(|manifest| serde_json::to_string(&manifest).map_err(|e| e.to_string()))
        {
            Ok(json) => {
                println!("{json}");
                return;
            }
            Err(err) => {
                eprintln!("failed to print action manifest: {err}");
                std::process::exit(1);
            }
        }
    }
    let mut initial_view = None;
    let drive_flags = drive::flags::parse_drive_flags(&args);

    // Simple CLI arg parser for the Tauri process
    for i in 0..args.len() {
        if args[i] == "--command" && i + 1 < args.len() {
            initial_view = Some(args[i + 1].clone());
        }
    }

    let persistent_daemon = std::sync::Arc::new(commands::daemon::PersistentDaemon::default());
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .append_invoke_initialization_script(if drive_flags.drive {
            drive::bridge::DRIVE_ISOLATION_SCRIPT
        } else {
            ""
        })
        .manage(GuiState {
            initial_view: Mutex::new(initial_view),
        })
        .manage(if drive_flags.drive {
            drive::bridge::DriveRuntime::pending_live()
        } else {
            drive::bridge::DriveRuntime::off()
        })
        .manage(commands::mic::MicCaptureState::default())
        .manage(commands::pty::PtyManager::default())
        .manage(commands::pty::warp::PtyWarpState::new_default())
        .manage(commands::accounts::SharedAccountManager::new_default())
        .manage(persistent_daemon.clone())
        .manage(std::sync::Arc::new(remote::backend::BackendState::new(
            persistent_daemon,
        )))
        .manage(std::sync::Arc::new(
            commands::browser::BrowserState::default(),
        ))
        .manage(std::sync::Arc::new(
            commands::mens_serve::MensServeState::default(),
        ))
        .setup(move |app| {
            if drive_flags.drive {
                let runtime = app.state::<drive::bridge::DriveRuntime>();
                if let Err(err) =
                    drive::bridge::start_live(&app.handle().clone(), drive_flags, &runtime)
                {
                    eprintln!("axis drive listener failed to start: {err}");
                    tracing::error!(error = %err, "axis drive listener failed to start");
                }
            }
            if drive_flags.drive && !drive_flags.show {
                drive::bridge::hide_drive_window_early(&app.handle().clone());
            }
            // `.setup()` runs synchronously on a worker thread already inside
            // the #[tokio::main] runtime — block_in_place runs the short-lived
            // Drive store reset check (when VOX_GUI_DRIVE_STORE_ROOT is set)
            // and immediately drops the connection so `vox-gui` holds zero open
            // `VoxDb` handles while `vox-orchestrator-d` runs.
            tokio::task::block_in_place(|| {
                tauri::async_runtime::block_on(
                    commands::gui_db_pool::GuiDbPool::reset_drive_store_if_requested(),
                );
            });

            // Single persistent orchestrator daemon shared by tool calls,
            // approvals, and the status/event streams. Warm it synchronously
            // so the first chat send is not racing a cold spawn (up to `DAEMON_CONNECT_TIMEOUT`).
            let daemon = app
                .state::<std::sync::Arc<commands::daemon::PersistentDaemon>>()
                .inner()
                .clone();
            let backend = app
                .state::<std::sync::Arc<remote::backend::BackendState>>()
                .inner()
                .clone();
            if let Err(err) =
                tokio::task::block_in_place(|| tauri::async_runtime::block_on(daemon.ensure()))
            {
                tracing::warn!(
                    error = %err,
                    "orchestrator daemon not ready at Axis launch; streams will retry"
                );
            }
            // B1: start the live orchestrator status stream, re-emitting each
            // snapshot as the "vox://orch-status" Tauri event.
            commands::orchestrator::spawn_orchestrator_status_stream(
                app.handle().clone(),
                daemon.clone(),
                backend.clone(),
            );
            // B4: start the live agent-event stream, re-emitting each AgentEvent
            // as the "vox://agent-events" Tauri event.
            commands::orchestrator::spawn_agent_event_stream(
                app.handle().clone(),
                daemon.clone(),
                backend.clone(),
            );
            // T3.1: background supervision task — periodically pings the
            // cached orchestrator daemon and clears/re-resolves it if it has
            // gone unreachable, so liveness is actively monitored rather than
            // only checked reactively the next time a stream/command touches
            // the daemon.
            daemon.clone().spawn_supervisor();
            // F2: Scientia queue + discovery push bridges poll the active backend.
            commands::scientia::spawn_scientia_queue_stream(app.handle().clone(), backend.clone());
            commands::scientia::spawn_discovery_surfaced_stream(
                app.handle().clone(),
                backend.clone(),
            );
            let browser_state = app
                .state::<std::sync::Arc<commands::browser::BrowserState>>()
                .inner()
                .clone();
            commands::browser::spawn_browser_frame_stream(
                app.handle().clone(),
                daemon,
                browser_state.clone(),
            );
            commands::browser::emit_preview_available_from_env(app.handle().clone(), browser_state);
            // Reactive Runtime settings: forward vox-config change bumps to the webview
            // as "vox://llm-config-changed" so the settings surface refreshes live.
            commands::user_config::spawn_llm_config_bridge(app.handle().clone());
            // B2: forward vox-config snapshot bumps to the webview as
            // "vox://orchestrator-config-changed" so the Orchestrator settings
            // surface refreshes live after set_orchestrator_config writes.
            commands::orchestrator::spawn_orchestrator_config_watch(app.handle().clone());
            Ok(())
        })
        .invoke_handler(axis_invoke_handler![
            commands::activity::activity_query,
            commands::catalog::get_command_catalog,
            commands::discovery::discovery_suggest,
            commands::discovery::discovery_help,
            commands::discovery::discovery_record,
            commands::pty::pty_spawn,
            commands::pty::pty_write,
            commands::pty::pty_close,
            commands::pty::term_session_open,
            commands::pty::term_session_list,
            commands::pty::term_session_attach,
            commands::pty::term_session_input,
            commands::pty::term_session_submit,
            commands::pty::term_session_resize,
            commands::pty::term_session_close,
            commands::pty::term_session_set_security,
            commands::pty::term_session_set_control,
            commands::pty::term_session_pin,
            commands::pty::term_session_promote_bg,
            commands::pty::term_history_record,
            commands::pty::term_history_query,
            commands::pty::term_history_clear,
            commands::pty::term_complete,
            commands::pty::term_runbooks_list,
            commands::pty::term_session_voxify,
            commands::pty::term_agent_prompt,
            commands::pty::term_agent_explain_fix,
            commands::pty::term_agent_cancel,
            commands::pty::term_slash_exec,
            commands::pty::term_block_feedback,
            commands::console_a2a::send_to_agent,
            commands::console_a2a::send_terminal_block_to_agent,
            commands::action_manifest::get_action_manifest,
            commands::execute::execute_command,
            commands::devlog::log_frontend,
            commands::app_state::get_initial_view,
            drive::bridge::get_drive_mode,
            drive::bridge::drive_set_ready,
            drive::bridge::drive_respond,
            commands::build_info::get_build_info,
            commands::chat::chat_create_session,
            commands::chat::chat_list_sessions,
            commands::harness_eval::harness_eval_history,
            commands::harness_eval::harness_eval_regressions,
            commands::harness_issues::scan_training_corpus,
            commands::harness_issues::propose_harness_issue_fix,
            commands::harness_issues::list_harness_fix_proposals,
            commands::harness_issues::resolve_harness_fix_proposal,
            commands::harness_issues::list_harness_issues,
            commands::harness_issues::list_harness_issues_for_session,
            commands::harness_issues::record_harness_issue_decision,
            commands::chat::chat_get_messages,
            commands::chat::chat_append_message,
            commands::chat::chat_send_message,
            commands::chat_arena_branch::chat_arena_compare,
            commands::chat_arena_branch::chat_arena_vote,
            commands::chat_arena_branch::chat_fork_session,
            commands::chat_arena_branch::chat_rewind_to_turn,
            commands::chat_turn::chat_turn,
            commands::chat::secretary_confirm_task,
            commands::chat::chat_rename_session,
            commands::chat::chat_archive_session,
            commands::chat::chat_unarchive_session,
            commands::accounts::get_active_account,
            commands::accounts::list_accounts,
            commands::accounts::create_local_account,
            commands::accounts::switch_account,
            commands::accounts::sign_out_account,
            commands::accounts::sign_out_all_accounts,
            commands::accounts::list_auth_providers,
            commands::accounts::start_oauth_sign_in,
            commands::accounts::start_email_otp,
            commands::accounts::verify_email_otp,
            commands::accounts::start_email_magic_link,
            commands::telemetry::get_account_telemetry_state,
            commands::telemetry::set_telemetry_consent_mode,
            commands::telemetry::set_account_telemetry_opt_in,
            commands::telemetry::rotate_account_telemetry_id,
            commands::telemetry::preview_telemetry_spool,
            commands::telemetry::telemetry_record_axis_usage,
            commands::harness::get_task_diff,
            commands::graphify::vox_graphify_status,
            commands::harness::list_repo_files,
            commands::control_plane::submit_orchestrator_task,
            commands::control_plane::pause_orchestrator_agent,
            commands::control_plane::resume_orchestrator_agent,
            commands::control_plane::doubt_orchestrator_task,
            commands::control_plane::overrule_orchestrator_task,
            commands::control_plane::list_orchestrator_tasks,
            commands::control_plane::edit_orchestrator_task,
            commands::control_plane::cancel_orchestrator_task,
            commands::control_plane::interrupt_orchestrator_task,
            commands::control_plane::reorder_orchestrator_task,
            commands::control_plane::approve_orchestrator_task_plan,
            commands::control_plane::skip_orchestrator_verify,
            commands::control_plane::force_orchestrator_verify,
            commands::orchestrator::get_orchestrator_config,
            commands::orchestrator::get_orchestrator_config_catalog,
            commands::orchestrator::get_task_policy_overrides,
            commands::orchestrator::resolve_default_task_policy,
            commands::orchestrator::set_task_policy_override,
            commands::orchestrator::clear_task_policy_override,
            commands::llm_settings::get_llm_config,
            commands::llm_settings::set_llm_config,
            commands::llm_settings::openrouter_key_status,
            commands::models::inference_provider_status,
            commands::mens_serve::mens_serve_status,
            commands::mens_serve::mens_serve_start,
            commands::mens_serve::mens_serve_stop,
            commands::mens_run_reports::mens_run_reports,
            commands::mens_run_reports::mens_ladder_status,
            commands::mens_cell_scorecard::mens_cell_scorecard,
            commands::mens_run_reports::mens_save_custom_spoke,
            commands::mens_run_reports::mens_save_crucible_config,
            commands::mens_run_reports::mens_live_telemetry,
            commands::mens_run_reports::mens_corpus_studio_snapshot,
            commands::mens_run_reports::mens_corpus_read_jsonl,
            commands::mens_run_reports::mens_corpus_save_jsonl_row,
            commands::mens_run_reports::mens_corpus_rebuild_mix,
            commands::docs_index::vox_docs_index,
            commands::docs_index::read_doc_markdown,
            commands::docs_index::write_doc_markdown,
            commands::orchestrator::get_orchestrator_status,
            commands::orchestrator::get_orchestrator_status_bin,
            commands::orchestrator::set_orchestrator_config,
            commands::context_budget::get_context_budget,
            commands::context_budget::set_context_budget_strategy,
            commands::context_budget::get_session_context_pins,
            commands::context_budget::set_session_context_pins,
            commands::context_budget::get_session_chat_posture,
            commands::context_budget::set_session_chat_posture,
            commands::context_budget::clear_session_tool_results,
            commands::hopper::hopper_list,
            commands::hopper::hopper_submit,
            commands::hopper::hopper_reprioritize,
            commands::hopper::hopper_rename,
            commands::hopper::hopper_cancel,
            commands::hopper::hopper_mark_done,
            commands::predict::predict_complete,
            commands::predict::predict_status,
            commands::predict::predict_feedback,
            commands::dynamic_mapping::get_command_metadata,
            commands::dynamic_mapping::get_full_registry,
            commands::models::list_model_cards,
            commands::models_host::search_model_cards,
            commands::models::get_models_snapshot,
            commands::model_active::get_active_model,
            commands::model_active::set_active_model,
            commands::models_host::get_auto_model_recommendation,
            commands::models::get_routing_summary_live,
            commands::models::get_model_leaderboard,
            commands::models::set_routing_priority,
            commands::models::get_routing_intentions,
            commands::models::nudge_routing_intention,
            commands::models::get_selection_policy,
            commands::models::set_selection_policy,
            commands::models::get_model_scoreboard,
            commands::models_host::explain_model_selection,
            commands::models_host::suggest_model_for_task,
            commands::routing_explain::explain_routing,
            commands::routing_explain::get_routing_health,
            commands::routing_explain::get_free_pool_budgets,
            commands::memory::get_memory_status,
            commands::memory::mnemosyne_recall,
            commands::memory::mnemosyne_reindex,
            commands::knowledge::list_knowledge_nodes,
            commands::knowledge::delete_knowledge_node,
            commands::knowledge::get_kb_health,
            commands::knowledge::ingest_text,
            commands::knowledge::ingest_url,
            commands::knowledge::save_research_session_to_kb,
            commands::preferences::get_gui_preference,
            commands::preferences::set_gui_preference,
            commands::runs::start_gui_run,
            commands::runs::finish_gui_run,
            commands::runs::list_gui_runs,
            commands::runs::get_gui_run,
            commands::mcp::invoke_mcp_tool,
            commands::gsd::gsd_get_status,
            commands::gsd::gsd_get_progress,
            commands::gsd::gsd_new_milestone,
            commands::gsd::gsd_discuss_phase,
            commands::gsd::gsd_plan_phase,
            commands::gsd::gsd_execute_phase,
            commands::gsd::gsd_verify_work,
            commands::gsd::gsd_complete_milestone,
            commands::gsd::gsd_list_documents,
            commands::gsd::gsd_store_document,
            commands::gsd::gsd_get_document,
            commands::plan_panel::update_plan_node,
            commands::plan_panel::insert_plan_node,
            commands::plan_panel::approve_plan_nodes,
            commands::plan_panel::list_plan_nodes,
            commands::plan_panel::plan_open_task_counts,
            commands::plan_panel::latest_plan_session_for_chat,
            commands::secrets::list_secret_status,
            commands::secrets::set_secret,
            commands::secrets::remove_secret,
            commands::secrets::secrets_backend_status,
            commands::secrets::import_env,
            commands::secrets::migrate_auth_store,
            commands::oauth::oauth_login_openrouter,
            commands::oauth::verify_openrouter_key,
            commands::user_config::get_user_config,
            commands::user_config::set_user_config,
            commands::user_config::reset_user_config,
            commands::llm_spend::get_llm_spend,
            commands::stt_config::get_stt_config,
            commands::stt_config::set_stt_config,
            commands::gamify::get_ludus_profile,
            commands::gamify::list_ludus_notifications,
            commands::gamify::ack_ludus_notification,
            commands::gamify_settings::get_gamify_settings,
            commands::gamify_settings::set_gamify_settings,
            commands::gamify::record_gui_event,
            commands::gamify::list_gamify_leaderboard,
            commands::gamify::list_gamify_companions,
            commands::gamify::list_gamify_quests,
            commands::gamify::gamify_due_actions,
            commands::gamify::gamify_kpi_summary,
            commands::workspace_town::workspace_town_scan,
            commands::harness_town::harness_ci_fleet_status,
            commands::harness_town::vcs_town_status,
            commands::harness_town::mcp_servers_status,
            commands::research::start_research_async,
            commands::research::flag_research_misleading,
            commands::research_host::save_research_doc,
            commands::research::persist_research_claims,
            commands::research::generate_research_doc_draft,
            commands::research::publish_research_doc,
            commands::research_host::execute_sandbox_probe,
            commands::search_probe::get_research_engine_status,
            commands::search_probe::save_research_engine_config,
            commands::search_probe::probe_search_provider,
            commands::search_probe::probe_all_search_providers,
            commands::scientia::list_research_sessions,
            commands::scientia::get_research_session_detail,
            commands::scientia::list_publication_manifests,
            commands::scientia::scientia_dashboard_snapshot,
            commands::scientia::scientia_cost_rollup,
            commands::scientia::promote_scientia_candidate,
            commands::scientia::scientia_publication_manuscript,
            commands::scientia::scientia_publication_latex,
            commands::scientia::scientia_publication_finding_page,
            commands::scientia::scientia_publication_extract_claims,
            commands::scientia::scientia_publication_replay,
            commands::scientia::scientia_publication_claims,
            commands::scientia::scientia_publication_venue_recommend,
            commands::scientia::scientia_publication_flywheel_advance,
            commands::scientia::scientia_publication_arxiv_bundle,
            commands::scientia::scientia_publication_arxiv_readiness,
            commands::scientia::scientia_publication_classify,
            commands::scientia::scientia_publication_stage_advance,
            commands::scientia::scientia_v76_audit_diff,
            commands::oratio::oratio_transcribe,
            commands::scientia_review::list_publication_review_queue,
            commands::scientia_review::record_publication_claim_review,
            commands::scientia_review::nanopublish_approved_claim,
            commands::scientia_review::suggest_evidence_improvements,
            commands::scientia_review::get_novelty_assessment,
            commands::scientia_review::list_discovery_inbox,
            commands::scientia_review::acknowledge_discovery,
            commands::scientia_review::get_completion_report,
            commands::scientia_review::run_autofill,
            commands::scientia_review::get_archive_status,
            commands::search::vox_search_query,
            commands::locator::open_locator,
            commands::policy::policy_list,
            commands::policy::policy_show,
            commands::policy::policy_status,
            commands::policy::list_branches,
            commands::policy::provision_parallel_worktrees,
            commands::policy::policy_set_enabled,
            commands::policy::policy_edit,
            commands::vcs_isolation::get_vcs_isolation,
            commands::vcs_isolation::set_vcs_isolation_strategy,
            commands::browser::preview_status,
            commands::browser::preview_start,
            commands::browser::preview_stop,
            commands::browser::browser_open_session,
            commands::browser::browser_close_session,
            commands::browser::browser_close_page,
            commands::browser::browser_list_pages,
            commands::browser::browser_attach_session,
            commands::browser::browser_page_info,
            commands::browser::browser_navigate,
            commands::browser::browser_goto_url,
            commands::browser::browser_scroll,
            commands::browser::browser_click_xy,
            commands::browser::browser_type_text,
            commands::browser::browser_input_key,
            commands::browser::browser_set_control_mode,
            commands::browser::browser_snapshot,
            commands::browser::browser_screenshot_frame,
            commands::browser::browser_session_status,
            commands::browser::browser_validate_playwright,
            commands::browser::browser_act,
            commands::browser::browser_extract,
            commands::browser::browser_extract_json,
            commands::browser::browser_click_ref,
            commands::browser::browser_fill_ref,
            commands::browser::browser_wait_for,
            commands::browser::browser_read_dom,
            commands::signing::signing_key_status,
            commands::signing::rotate_signing_key,
            commands::mesh::list_trusted_nodes,
            commands::mesh::trust_mesh_node,
            commands::mesh::untrust_mesh_node,
            commands::mic::start_mic_capture,
            commands::mic::stop_mic_capture_and_transcribe,
            commands::mission_control::list_subagent_tree,
            commands::mission_control::list_mc_approvals,
            commands::mission_control::set_task_mesh_policy,
            commands::mission_control::concilium_snapshot,
            commands::mission_control::concilium_board,
            commands::mission_control::concilium_placement,
            commands::mission_control::concilium_pilot_action,
            commands::daemon::orchestrator_daemon_ready,
            commands::daemon::orchestrator_version_mismatch,
            commands::axis_remote::axis_connect_remote,
            commands::axis_remote::axis_disconnect_remote,
            commands::axis_remote::axis_backend_status,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let RunEvent::Exit = event {
                // Policy: kill orchestrator only if this Axis spawned it.
                // Adopted shared daemons stay up for CLI / MCP.
                if let Some(daemon) =
                    app_handle.try_state::<std::sync::Arc<commands::daemon::PersistentDaemon>>()
                {
                    daemon.inner().shutdown_if_spawned();
                }
                // Same policy for `vox mens serve`: don't orphan a spawned
                // child (with a loaded model + bound port) past GUI exit.
                if let Some(mens_serve) =
                    app_handle.try_state::<std::sync::Arc<commands::mens_serve::MensServeState>>()
                {
                    mens_serve.inner().shutdown_if_spawned();
                }
            }
        });
}
