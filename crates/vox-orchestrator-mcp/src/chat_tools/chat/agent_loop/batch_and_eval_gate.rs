use super::*;

pub(crate) fn apply_repair_escalation_to_config(
    state: &ServerState,
    llm_config_template: &LlmConfig,
    config: &mut LlmConfig,
    telemetry: &mut std::collections::HashMap<String, serde_json::Value>,
) {
    if config.temperature.is_none() {
        config.temperature = Some(0.1);
    }
    config.telemetry_strength_tag = Some("sota_repair_cascade".to_string());
    let escalated_pick = {
        let models_handle = state.orchestrator.models_handle();
        crate::sync_poison::poison_rw_read(models_handle.read(), "models registry")
            .ok()
            .and_then(|reg| {
                let mut repair_intent = vox_orchestrator::models::SelectionIntent::repair_loop();
                repair_intent.prefer_local = true;
                repair_intent.allow_free_in_performance_mode = true;
                let req =
                    vox_orchestrator::models::ModelSelectionRequest::from_intent(repair_intent);
                vox_orchestrator::models::decide(&req, &reg).map(|d| d.outcome.model_spec)
            })
    };
    if let Some(spec) = escalated_pick {
        telemetry.insert(
            "escalated_repair_model_id".to_string(),
            serde_json::Value::String(spec.id.clone()),
        );
        if llm_config_template.base_url.is_none()
            && let Some(escalated_cfg) = model_spec_to_llm_config(&spec)
        {
            config.provider = escalated_cfg.provider;
            config.model = escalated_cfg.model;
            config.max_tokens = escalated_cfg.max_tokens;
        }
    }
}

/// Apply post-tool confidence escalation (`DEC-02`, `DEC-03`).
///
/// - When `pack` is `None`: returns `false` and leaves `config` and `telemetry` untouched.
/// - When `pack` is `Some(p)`:
///   - Rejects `PostToolDirective::DraftPr` if `!shortlist_has_pr_tool` and records
///     `"post_tool_rejected_directive": "draft_pr"` in `telemetry`.
///   - When `p.should_reenter_repair_escalation()` (`model_still_ok_prob < confidence_threshold`
///     or `PostToolDirective::ReenterRepairLoop`), re-enters `apply_repair_escalation_to_config`
///     (`SelectionIntent::repair_loop()` with `prefer_local = true` and
///     `allow_free_in_performance_mode = true`) and records `"post_tool_low_confidence_escalated": true`.
pub fn apply_post_tool_confidence_escalation(
    state: &ServerState,
    llm_config_template: &LlmConfig,
    config: &mut LlmConfig,
    telemetry: &mut std::collections::HashMap<String, serde_json::Value>,
    pack: Option<&super::lifecycle_hooks::PostToolDecisionPack>,
    shortlist_has_pr_tool: bool,
) -> bool {
    let Some(pack) = pack else {
        return false;
    };
    if pack.directive == Some(super::lifecycle_hooks::PostToolDirective::DraftPr)
        && !shortlist_has_pr_tool
    {
        telemetry.insert(
            "post_tool_rejected_directive".to_string(),
            serde_json::Value::String("draft_pr".to_string()),
        );
    } else if let Some(d) = pack.effective_directive(shortlist_has_pr_tool) {
        telemetry.insert(
            "post_tool_effective_directive".to_string(),
            serde_json::json!(d),
        );
    }
    if pack.should_reenter_repair_escalation() {
        apply_repair_escalation_to_config(state, llm_config_template, config, telemetry);
        telemetry.insert(
            "post_tool_low_confidence_escalated".to_string(),
            serde_json::Value::Bool(true),
        );
        telemetry.insert(
            "post_tool_model_still_ok_prob".to_string(),
            serde_json::json!(pack.model_still_ok_prob),
        );
        return true;
    }
    false
}

pub(super) fn is_read_only_memoizable(name: &str) -> bool {
    !matches!(
        name,
        "vox_spawn_agent" | "vox_submit_task" | "vox_resolve_approval"
    ) && !crate::scope_guard::WRITE_TOOLS.contains(&name)
        && TOOL_REGISTRY
            .iter()
            .find(|e| e.name == name)
            .is_some_and(|e| e.http_read_role_eligible)
}

/// Per-turn SchemaShield repair budget: tool name -> attempts already spent (`TRIAGE-05`).
pub(super) type SchemaShieldAttempts = std::collections::HashMap<String, u8>;

/// SchemaShield is fail-closed by default on the agent-loop dispatch path; `VOX_SCHEMASHIELD_ENFORCE=0` opts out.
fn schemashield_enforced() -> bool {
    !matches!(
        std::env::var("VOX_SCHEMASHIELD_ENFORCE").as_deref(),
        Ok("0" | "false" | "off")
    )
}

/// Arm `dispatch` pre-validation: enforce flag plus the repair attempt count for this tool (`TRIAGE-05`).
fn arm_schemashield(args: &mut serde_json::Value, attempt: u8) {
    if !schemashield_enforced() {
        return;
    }
    if args.is_null() {
        *args = serde_json::Value::Object(serde_json::Map::new());
    }
    if let Some(obj) = args.as_object_mut() {
        obj.insert("__schemashield_enforce".into(), true.into());
        obj.insert("__schemashield_attempt".into(), attempt.into());
    }
}

/// A SchemaShield card (repair or terminal) spends the tool's single repair attempt; any other
/// result clears it. A terminal card keeps the budget spent so later drifted calls fail closed.
fn record_schemashield_outcome(attempts: &mut SchemaShieldAttempts, tool: &str, body: &str) {
    let is_card = serde_json::from_str::<serde_json::Value>(body).is_ok_and(|v| {
        v["schema_version"] == crate::schema_shield::SCHEMA_SHIELD_CARD_VERSION
            && v["success"] == false
    });
    if is_card {
        attempts.insert(tool.to_string(), 1);
    } else {
        attempts.remove(tool);
    }
}

/// CLI/shell tools whose stdout is noisy build/test output (`TRIAGE-01`); returns the command line.
fn cli_command_for(tool: &str, args: &serde_json::Value) -> Option<String> {
    match tool {
        "vox_run_tests" => Some("cargo test".to_string()),
        "vox_terminal_exec" | "vox_terminal_read" => Some(
            args.get("command")
                .and_then(|v| v.as_str())
                .unwrap_or(tool)
                .to_string(),
        ),
        _ => None,
    }
}

/// Run [`prune_cli_stdout_rtk`] over a CLI tool result, raw output tee'd under `tee_dir` (`TRIAGE-01`).
/// JSON envelopes have only their `stdout`/`stderr`/`output` string leaves pruned; plain text is pruned whole.
pub(super) fn prune_cli_tool_result(
    command: &str,
    body: &str,
    tee_dir: &std::path::Path,
) -> String {
    fn walk(v: &mut serde_json::Value, command: &str, tee_dir: &std::path::Path) {
        match v {
            serde_json::Value::Object(map) => {
                for (k, child) in map.iter_mut() {
                    match child {
                        serde_json::Value::String(text)
                            if matches!(k.as_str(), "stdout" | "stderr" | "output") =>
                        {
                            *text = super::lifecycle_hooks::prune_cli_stdout_rtk(
                                command,
                                text,
                                Some(tee_dir),
                            )
                            .pruned;
                        }
                        other => walk(other, command, tee_dir),
                    }
                }
            }
            serde_json::Value::Array(items) => {
                items.iter_mut().for_each(|c| walk(c, command, tee_dir));
            }
            _ => {}
        }
    }
    match serde_json::from_str::<serde_json::Value>(body) {
        Ok(mut v) if v.is_object() || v.is_array() => {
            walk(&mut v, command, tee_dir);
            v.to_string()
        }
        _ => super::lifecycle_hooks::prune_cli_stdout_rtk(command, body, Some(tee_dir)).pruned,
    }
}

/// Append compact SchemaShield repair cards for compiler error diagnostics found in a tool result
/// (`data.diagnostics`, e.g. `vox_validate_file`) as `data.repair_cards` (`TRIAGE-02`).
pub(super) fn attach_compiler_repair_cards(body: &str) -> Option<String> {
    use vox_compiler::typeck::diagnostics::{TypeckSeverity, VoxCompilerDiagnosticPayload};
    const MAX_CARDS: usize = 5;
    if !body.contains("\"error_code\"") {
        return None;
    }
    let mut v: serde_json::Value = serde_json::from_str(body).ok()?;
    let cards: Vec<serde_json::Value> = v["data"]["diagnostics"]
        .as_array()?
        .iter()
        .filter_map(|d| serde_json::from_value::<VoxCompilerDiagnosticPayload>(d.clone()).ok())
        .filter(|d| d.severity == TypeckSeverity::Error)
        .take(MAX_CARDS)
        .map(|d| d.to_schemashield_error_card())
        .collect();
    if cards.is_empty() {
        return None;
    }
    v["data"]["repair_cards"] = serde_json::Value::Array(cards);
    Some(v.to_string())
}

/// Dispatch a tool-call batch with per-turn SchemaShield enforcement: a drifted call gets a repair
/// card, its next call of the same tool is sent with `__schemashield_attempt = 1` (one retry), and a
/// second failure is a terminal rejection (`TRIAGE-05`).
#[allow(clippy::too_many_arguments)]
pub(super) async fn dispatch_tool_calls_batch(
    state: &ServerState,
    session_id: Option<&str>,
    turn_id: Option<&str>,
    permission_mode: Option<&str>,
    calls: &[vox_actor_runtime::llm::EgressToolCall],
    read_tool_memo: &std::collections::HashMap<(String, String), (usize, String, String)>,
    parallel_tool_batches_executed: &mut usize,
    telemetry: &mut std::collections::HashMap<String, serde_json::Value>,
    schemashield_attempts: &mut SchemaShieldAttempts,
) -> Vec<(
    Result<String, anyhow::Error>,
    Option<crate::dispatch::ToolReceiptOutcome>,
)> {
    let out = dispatch_tool_calls_batch_inner(
        state,
        session_id,
        turn_id,
        permission_mode,
        calls,
        read_tool_memo,
        parallel_tool_batches_executed,
        telemetry,
        schemashield_attempts,
    )
    .await;
    for (call, (res, _)) in calls.iter().zip(&out) {
        if let Ok(body) = res {
            record_schemashield_outcome(schemashield_attempts, &call.name, body);
        }
    }
    out
}

/// Emit live intra-turn tool-call start/completion events onto the orchestrator event bus (`OBS-01`)
/// using existing Tier-B `AgentEventKind` variants so exhaustive matches stay untouched.
fn emit_tool_call_lifecycle_event(
    state: &ServerState,
    phase: &str,
    tool_name: &str,
    session_id: Option<&str>,
    eff_repo: &crate::effective_repo::EffectiveRepoContext,
    ok: Option<bool>,
) {
    let status = ok
        .map(|success| if success { "ok" } else { "error" })
        .unwrap_or("started");
    let summary = serde_json::json!({
        "event": format!("tool_call_{phase}"),
        "tool_name": tool_name,
        "session_id": session_id,
        "project_id": eff_repo.project_id,
        "repository_id": eff_repo.repository_id,
        "status": status,
        "ok": ok,
    })
    .to_string();
    state
        .orchestrator
        .event_bus()
        .emit(vox_orchestrator::events::AgentEventKind::MessageSent {
            from: vox_orchestrator::AgentId(0),
            to: None,
            summary,
        });
    if let Some(success) = ok {
        state.orchestrator.event_bus().emit(
            vox_orchestrator::events::AgentEventKind::ToolCallDispatched {
                task_id: vox_orchestrator::TaskId(0),
                agent_id: vox_orchestrator::AgentId(0),
                tool_name: tool_name.to_string(),
                ok: success,
            },
        );
    }
}

/// Resolve the per-call [`crate::effective_repo::EffectiveRepoContext`] from selectors in
/// `args`, falling back to `active_effective_repo(state)` when no selector is present (`F09`).
pub(super) fn resolve_call_effective_repo(
    state: &ServerState,
    tool_name: &str,
    args: &serde_json::Value,
) -> Result<crate::effective_repo::EffectiveRepoContext, String> {
    let (project_id, repository_id, repo_root) =
        crate::effective_repo::extract_repo_selectors(tool_name, args);
    if project_id.is_some() || repository_id.is_some() || repo_root.is_some() {
        crate::effective_repo::resolve_effective_repo(state, project_id, repository_id, repo_root)
    } else {
        Ok(crate::effective_repo::active_effective_repo(state))
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn dispatch_tool_calls_batch_inner(
    state: &ServerState,
    session_id: Option<&str>,
    turn_id: Option<&str>,
    permission_mode: Option<&str>,
    calls: &[vox_actor_runtime::llm::EgressToolCall],
    read_tool_memo: &std::collections::HashMap<(String, String), (usize, String, String)>,
    parallel_tool_batches_executed: &mut usize,
    telemetry: &mut std::collections::HashMap<String, serde_json::Value>,
    schemashield_attempts: &SchemaShieldAttempts,
) -> Vec<(
    Result<String, anyhow::Error>,
    Option<crate::dispatch::ToolReceiptOutcome>,
)> {
    let active_skill_id = crate::dispatch::CURRENT_ACTIVE_SKILL_ID
        .try_with(Clone::clone)
        .ok()
        .flatten();
    let all_read_only_batch =
        calls.len() >= 2 && calls.iter().all(|c| is_read_only_memoizable(&c.name));
    if all_read_only_batch {
        *parallel_tool_batches_executed += 1;
        telemetry.insert(
            "parallel_tool_batches_executed".to_string(),
            serde_json::json!(*parallel_tool_batches_executed),
        );
        let memo_snapshot = read_tool_memo.clone();
        let futs = calls.iter().map(|call| {
            let mut dispatch_args = call.arguments.clone();
            let trace_ctx = (
                session_id.map(str::to_string),
                turn_id.map(str::to_string),
                Some(call.id.clone()),
            );
            let hook_decision =
                evaluate_pre_tool_use_hook_for_mode(&call.name, &dispatch_args, permission_mode);
            let attempt = schemashield_attempts.get(&call.name).copied().unwrap_or(0);
            let active_skill_id = active_skill_id.clone();
            let memo_snapshot = &memo_snapshot;
            async move {
                let hook_note = match hook_decision {
                    HookDecision::Block { reason } => {
                        let blocked = serde_json::json!({"success": false, "error": reason, "hook_event": "PreToolUse"}).to_string();
                        return (Ok(blocked), None);
                    }
                    HookDecision::Allow { updated_input, additional_context } => {
                        if let Some(u) = updated_input { dispatch_args = u; }
                        additional_context
                    }
                };
                let call_eff_repo = match resolve_call_effective_repo(state, &call.name, &dispatch_args) {
                    Ok(repo) => repo,
                    Err(err) => {
                        let blocked = serde_json::json!({"success": false, "error": err}).to_string();
                        return (Ok(blocked), None);
                    }
                };
                let key = read_memo_key_for_repo(
                    call_eff_repo.repository_id.as_str(),
                    &call.name,
                    canonicalize_tool_args_json(&call.arguments),
                );
                let memo_hit = memo_snapshot.get(&key).cloned();
                if let Some((first_iter, short_hash, preview)) = memo_hit {
                    let dedup_json = serde_json::json!({
                        "success": true,
                        "data": {"deduped_read_hit": true, "tool": call.name, "first_iteration": first_iter, "blake3": short_hash, "preview": preview}
                    }).to_string();
                    (Ok(dedup_json), None)
                } else {
                    arm_schemashield(&mut dispatch_args, attempt);
                    emit_tool_call_lifecycle_event(
                        state,
                        "started",
                        &call.name,
                        session_id,
                        &call_eff_repo,
                        None,
                    );
                    let (mut res, receipt) = crate::dispatch::CURRENT_TOOL_TRACE
                        .scope(
                            trace_ctx,
                            crate::dispatch::CURRENT_ACTIVE_SKILL_ID.scope(
                                active_skill_id,
                                crate::floor_gate::with_agent_origin(
                                    crate::dispatch::handle_tool_call_with_receipt(state, &call.name, dispatch_args, permission_mode),
                                ),
                            ),
                        )
                        .await;
                    let ok = match &res {
                        Ok(body) => !crate::server_state::tool_json_envelope_is_error(body),
                        Err(_) => false,
                    };
                    emit_tool_call_lifecycle_event(
                        state,
                        "completed",
                        &call.name,
                        session_id,
                        &call_eff_repo,
                        Some(ok),
                    );
                    if let (Ok(body), Some(note)) = (&mut res, hook_note) {
                        body.push('\n');
                        body.push_str(&note);
                    }
                    (res, receipt)
                }
            }
        });
        return futures_util::future::join_all(futs).await;
    }

    let mut seq = Vec::with_capacity(calls.len());
    let mut hook_advisories: Vec<String> = Vec::new();
    for call in calls {
        let mut dispatch_args = call.arguments.clone();
        let mut hook_note: Option<String> = None;
        match evaluate_pre_tool_use_hook_for_mode(&call.name, &dispatch_args, permission_mode) {
            HookDecision::Block { reason } => {
                let blocked = serde_json::json!({"success": false, "error": reason, "hook_event": "PreToolUse"}).to_string();
                seq.push((Ok(blocked), None));
                continue;
            }
            HookDecision::Allow {
                updated_input,
                additional_context,
            } => {
                if let Some(u) = updated_input {
                    dispatch_args = u;
                }
                if let Some(note) = additional_context {
                    hook_advisories.push(note.clone());
                    hook_note = Some(note);
                }
            }
        }
        let call_eff_repo = match resolve_call_effective_repo(state, &call.name, &dispatch_args) {
            Ok(repo) => repo,
            Err(err) => {
                let blocked = serde_json::json!({"success": false, "error": err}).to_string();
                seq.push((Ok(blocked), None));
                continue;
            }
        };
        let memo_key = read_memo_key_for_repo(
            call_eff_repo.repository_id.as_str(),
            &call.name,
            canonicalize_tool_args_json(&call.arguments),
        );
        if is_read_only_memoizable(&call.name)
            && let Some((first_iter, short_hash, preview)) = read_tool_memo.get(&memo_key).cloned()
        {
            let dedup_json = serde_json::json!({
                "success": true,
                "data": {"deduped_read_hit": true, "tool": call.name, "first_iteration": first_iter, "blake3": short_hash, "preview": preview}
            }).to_string();
            seq.push((Ok(dedup_json), None));
            continue;
        }
        // Milestone v4.9 (`URBS-QUARANTINE-02`): Hard pre-execution write guardrail for quarantined districts.
        if crate::scope_guard::WRITE_TOOLS.contains(&call.name.as_str())
            || matches!(
                call.name.as_str(),
                "vox_write_file"
                    | "vox_edit_file"
                    | "vox_apply_structured_edit"
                    | "write_file"
                    | "edit_file"
                    | "delete_file"
            )
        {
            let target_path = dispatch_args
                .get("path")
                .or_else(|| dispatch_args.get("file_path"))
                .or_else(|| dispatch_args.get("target_file"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if let Some(matched_prefix) = state.is_path_quarantined_in_repo(
                call_eff_repo.repo_root.as_path(),
                call_eff_repo.repository_id.as_str(),
                target_path,
            ) {
                let guardrail_err = format!(
                    "[QUARANTINE GUARDRAIL: Path '{target_path}' is locked read-only by developer Clausura Ferrea (prefix '{matched_prefix}')]"
                );
                let blocked = serde_json::json!({
                    "success": false,
                    "error": guardrail_err,
                    "quarantine_blocked": true,
                    "quarantined_prefix": matched_prefix,
                })
                .to_string();
                telemetry.insert(
                    "quarantine_guardrail_blocks".to_string(),
                    serde_json::json!(1),
                );
                seq.push((Ok(blocked), None));
                continue;
            }
        }
        // T3 Wave 4/5 (`T3-LOOP-CHECKPOINT-01` & `T3-WORKTREE-CKPT-02`): Sparse pre-mutation Git plumbing shadow checkpoint
        // with monotonic per-session turn counter (`turn/1`, `turn/2`, `turn/3`, ...).
        if vox_orchestrator::agentos::checkpoint_engine::should_sparse_checkpoint(&call.name) {
            let ckpt_thread = session_id.filter(|s| !s.is_empty()).unwrap_or("default");
            let ckpt_turn = {
                let mut counters = state.checkpoint_turn_counters.lock();
                let entry = counters.entry(ckpt_thread.to_string()).or_insert(0);
                *entry += 1;
                *entry
            };
            let repo_root = call_eff_repo.repo_root.as_path();
            if let Ok(rec) = vox_orchestrator::agentos::checkpoint_engine::GitPlumbingCheckpointStore::capture_checkpoint(
                repo_root,
                ckpt_thread,
                ckpt_turn,
            ) {
                telemetry.insert(
                    "last_sparse_checkpoint_ref".to_string(),
                    serde_json::Value::String(rec.ref_name),
                );
            }
        }
        let bg_work_id = if matches!(call.name.as_str(), "vox_spawn_agent" | "vox_submit_task")
            && let Some(session) = session_id.filter(|s| !s.is_empty())
        {
            if dispatch_args.is_null() {
                dispatch_args = serde_json::Value::Object(serde_json::Map::new());
            }
            let awaited = dispatch_args
                .get("awaited")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            if let Some(obj) = dispatch_args.as_object_mut() {
                obj.insert(
                    "chat_session_id".to_string(),
                    serde_json::Value::String(session.to_string()),
                );
                obj.insert(
                    "origin_turn_id".to_string(),
                    serde_json::Value::String(call.id.clone()),
                );
            }
            let wid = format!("{}:{}", call.name, call.id);
            state.thread_run_queue.lock().register_background_work(
                session.to_string(),
                wid.clone(),
                awaited,
            );
            Some((session.to_string(), wid))
        } else {
            None
        };
        let trace_ctx = (
            session_id.map(str::to_string),
            turn_id.map(str::to_string),
            Some(call.id.clone()),
        );
        let cli_command = cli_command_for(&call.name, &dispatch_args);
        arm_schemashield(
            &mut dispatch_args,
            schemashield_attempts.get(&call.name).copied().unwrap_or(0),
        );
        emit_tool_call_lifecycle_event(
            state,
            "started",
            &call.name,
            session_id,
            &call_eff_repo,
            None,
        );
        let (mut res, receipt) = crate::dispatch::CURRENT_TOOL_TRACE
            .scope(
                trace_ctx,
                crate::dispatch::CURRENT_ACTIVE_SKILL_ID.scope(
                    active_skill_id.clone(),
                    crate::floor_gate::with_agent_origin(
                        crate::dispatch::handle_tool_call_with_receipt(
                            state,
                            &call.name,
                            dispatch_args,
                            permission_mode,
                        ),
                    ),
                ),
            )
            .await;
        let ok = match &res {
            Ok(body) => !crate::server_state::tool_json_envelope_is_error(body),
            Err(_) => false,
        };
        emit_tool_call_lifecycle_event(
            state,
            "completed",
            &call.name,
            session_id,
            &call_eff_repo,
            Some(ok),
        );
        if let Some((ref bg_session, ref wid)) = bg_work_id {
            state
                .thread_run_queue
                .lock()
                .complete_background_work(bg_session, wid);
        }
        if let (Ok(body), Some(command)) = (&mut res, cli_command) {
            *body = prune_cli_tool_result(
                &command,
                body,
                &call_eff_repo.repo_root.join(".vox/cache/tee"),
            );
        }
        if let Ok(body) = &mut res
            && let Some(with_cards) = attach_compiler_repair_cards(body)
        {
            *body = with_cards;
        }
        if let (Ok(body), Some(note)) = (&mut res, hook_note) {
            body.push('\n');
            body.push_str(&note);
        }
        seq.push((res, receipt));
    }
    if !hook_advisories.is_empty() {
        telemetry.insert(
            "pre_tool_use_hook_advisories".to_string(),
            serde_json::json!(hook_advisories),
        );
    }
    if let Some(batch_note) = evaluate_post_tool_batch_hook(calls) {
        if let Some((Ok(last_body), _)) = seq.last_mut() {
            last_body.push('\n');
            last_body.push_str(&batch_note);
        }
        telemetry.insert(
            "post_tool_batch_hook_note".to_string(),
            serde_json::Value::String(batch_note),
        );
    }
    seq
}

pub(super) fn record_harness_issue_if_crossed(
    state: &ServerState,
    session_id: Option<&str>,
    harness_detection_enabled: bool,
    harness_scorer: &mut super::super::harness_issue_scorer::HarnessIssueScorer,
    call: &vox_actor_runtime::llm::EgressToolCall,
    content: &str,
) {
    if harness_detection_enabled {
        let is_error = content.starts_with("Error:")
            || crate::server_state::tool_json_envelope_is_error(content);
        // Redact before entering the scorer's activity buffer (sent to judge LLM and stored in evidence_json).
        let redacted_args = vox_redact::redact_args(&call.arguments).to_string();
        let redacted_content = if is_error {
            vox_redact::redact_owned(content)
        } else {
            String::new()
        };
        let crossed = harness_scorer.record(&call.name, &redacted_args, &redacted_content);
        if crossed {
            let recent_activity = harness_scorer.recent_activity();
            let db = state.db.clone();
            let session_key = session_id.map(str::to_string);
            // Resolve a concrete judge model ID rather than literal "auto".
            let judge_model = vox_orchestrator::models::select_with_default_registry(
                &vox_orchestrator::models::SelectionIntent::review(),
            )
            .map(|o| o.model_id)
            .unwrap_or_else(|| vox_config::model_defaults::JUDGE.to_string());
            tokio::spawn(async move {
                let Some(issue) =
                    super::super::harness_issue_judge::judge(&recent_activity, &judge_model).await
                else {
                    return;
                };
                let Some(db) = db else {
                    return;
                };
                // Dedup against any still-pending issue for this session/category.
                if let Some(session_key) = session_key.as_deref() {
                    match db
                        .has_pending_harness_issue_for_session(session_key, &issue.category)
                        .await
                    {
                        Ok(true) => return,
                        Ok(false) => {}
                        Err(e) => {
                            tracing::warn!(
                                target: "harness_issue_judge",
                                error = %e,
                                "failed to check for a pending duplicate harness issue"
                            );
                        }
                    }
                }
                let insert_result = db
                    .insert_harness_issue(vox_db::NewHarnessIssue {
                        source: "chat_session",
                        session_key: session_key.as_deref(),
                        target_path: None,
                        detected_at_ms: chrono::Utc::now().timestamp_millis(),
                        category: &issue.category,
                        severity: &issue.severity,
                        summary: &issue.summary,
                        evidence_json: &serde_json::json!({
                            "excerpt": recent_activity
                        })
                        .to_string(),
                    })
                    .await;
                if let Err(e) = insert_result {
                    // Partial unique index on (session_key, category) enforces dedup across concurrent judge tasks.
                    if e.to_string().to_ascii_lowercase().contains("unique") {
                        tracing::debug!(
                            target: "harness_issue_judge",
                            "duplicate harness issue insert raced with another judge task; dropped"
                        );
                    } else {
                        tracing::warn!(
                            target: "harness_issue_judge",
                            error = %e,
                            "failed to insert detected harness issue"
                        );
                    }
                }
            });
            harness_scorer.reset();
        }
    }
}

/// Hermetic `vox harness eval` (`agent-loop-terminates`) check (`crates/vox-cli/src/commands/harness/eval.rs`).
#[cfg(feature = "eval-gate")]
pub async fn eval_gate_agent_loop_terminates_check() -> Result<(), String> {
    use std::path::PathBuf;
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use vox_orchestrator::{
        AffinityGroupRegistry, Orchestrator, OrchestratorConfig, SessionConfig, SessionManager,
    };
    use vox_repository::{RepoCapabilities, RepositoryContext};
    use vox_skills::new_registry_arc;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    let server = MockServer::start().await;
    let tool_call_body = serde_json::json!({
        "id": "chatcmpl-eval-gate",
        "model": "test-model",
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [{"id": "call_1", "type": "function", "function": {"name": "vox_git_status", "arguments": "{}"}}],
            },
            "finish_reason": "tool_calls",
        }],
        "usage": {"prompt_tokens": 10, "completion_tokens": 5},
    });
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tool_call_body))
        .mount(&server)
        .await;

    let cfg = OrchestratorConfig::for_testing();
    let orch_cfg = cfg.clone();
    let groups = AffinityGroupRegistry::new(vec![]);
    let session_cfg = SessionConfig {
        persist: false,
        sessions_dir: std::env::temp_dir().join("vox-harness-eval-agent-loop-sessions"),
        ..SessionConfig::default()
    };
    let session_manager =
        SessionManager::new(session_cfg).map_err(|e| format!("session manager: {e}"))?;
    let repository = RepositoryContext {
        root: PathBuf::from("."),
        git_root: None,
        repository_id: "harness-eval-agent-loop".into(),
        origin_url: None,
        capabilities: RepoCapabilities {
            vox_project: false,
            cargo_workspace: false,
            cargo_package: false,
            node_workspace: false,
            python_project: false,
            go_module: false,
            git: false,
        },
        has_vox_agents_dir: false,
        vox_toml: None,
    };
    let state = ServerState::hermetic_stub(
        cfg,
        repository,
        Arc::new(Orchestrator::with_groups(orch_cfg, groups)),
        Arc::new(Mutex::new(session_manager)),
        new_registry_arc(),
    );

    let mut llm_config = LlmConfig::openrouter("test-model");
    llm_config.base_url = Some(format!("{}/chat/completions", server.uri()));
    llm_config.api_key = Some("test-key".into());
    llm_config.telemetry_skip_interaction = true;

    let max_iterations = 3;
    let outcome = run_agent_turn(
        &state,
        Some("eval-gate"),
        vec![],
        "system prompt".to_string(),
        "eval-gate: loop forever please".to_string(),
        None,
        None,
        llm_config,
        max_iterations,
        false,
    )
    .await?;

    if !outcome.hit_iteration_limit {
        return Err("expected the loop to hit its iteration cap and stop".to_string());
    }
    if outcome.tool_calls_made != max_iterations {
        return Err(format!(
            "expected {max_iterations} tool calls (one per iteration), got {}",
            outcome.tool_calls_made
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
/// Cross-session compiler-repair breaker (`feedback-loop-state.json`): counts failed
/// edit/verify attempts per `(workspace, file)`, resets on a clean result, and once
/// open tells the model to stop retrying that file.
pub(super) fn consult_persisted_repair_breaker(
    workspace_root: Option<&std::path::Path>,
    call: &vox_actor_runtime::llm::EgressToolCall,
    failed: bool,
    content: &mut String,
    telemetry: &mut std::collections::HashMap<String, serde_json::Value>,
) {
    const EDIT_TOOLS: &[&str] = &[
        "vox_apply_structured_edit",
        "vox_generate_code",
        "vox_edit_file",
        "vox_write_file",
        "vox_multi_edit",
        "vox_patch_file",
    ];
    if !EDIT_TOOLS.contains(&call.name.as_str()) {
        return;
    }
    let Some(file) = extract_normalized_paths_from_args(&call.arguments)
        .into_iter()
        .next()
    else {
        return;
    };
    let ws = workspace_root.map_or_else(|| "<none>".to_string(), |p| p.display().to_string());
    let store = crate::breaker_state::BreakerStore::default_store();
    if !failed {
        store.record_success(&ws, &file);
        return;
    }
    let st = store.record_failure(&ws, &file);
    telemetry.insert(
        "repair_breaker_failures".to_string(),
        serde_json::json!(st.failures),
    );
    if st.open {
        telemetry.insert(
            "repair_breaker_open".to_string(),
            serde_json::Value::Bool(true),
        );
        content.push_str(&format!(
            "\n[REPAIR CIRCUIT BREAKER OPEN: {} failed repair attempts on '{file}' across sessions. \
             Stop editing this file. Report the remaining diagnostics to the user and ask how to proceed.]",
            st.failures
        ));
    }
}

pub(super) async fn handle_repair_escalation_or_harvest_dpo(
    state: &ServerState,
    session_id: Option<&str>,
    turn_id: Option<&str>,
    trace_id: Option<&str>,
    trace_seq: &mut i64,
    tool_result_event_id: Option<i64>,
    classified_spoke: vox_corpus::training::contract::OrganicSpokeKind,
    user_message: &str,
    call: &vox_actor_runtime::llm::EgressToolCall,
    content: &mut String,
    is_error_or_verify_fail: bool,
    has_inline_verification_failure: bool,
    repair_repeated: bool,
    failed_tool_calls: &mut std::collections::HashMap<String, String>,
    synchronous_repair_interventions: &mut usize,
    repair_escalated: &mut bool,
    auto_dpo_pairs_harvested: &mut usize,
    telemetry: &mut std::collections::HashMap<String, serde_json::Value>,
) {
    consult_persisted_repair_breaker(
        state.workspace_root.as_deref(),
        call,
        is_error_or_verify_fail,
        content,
        telemetry,
    );
    let has_paper_code_warning = content.contains("[PAPER CODE WARNING:");
    if has_paper_code_warning {
        telemetry.insert(
            "unresolved_paper_code_warnings".to_string(),
            serde_json::json!(1),
        );
    }
    if is_error_or_verify_fail || has_paper_code_warning {
        if let Some(window) = build_edit_failure_recovery_window(
            state.workspace_root.as_deref(),
            &call.name,
            &call.arguments,
        ) {
            content.push_str(&window);
            telemetry.insert(
                "edit_window_recovery_injected".to_string(),
                serde_json::Value::Bool(true),
            );
        }
        let prior_failure_for_tool = failed_tool_calls
            .insert(call.name.clone(), call.arguments.to_string())
            .is_some();
        if has_inline_verification_failure || prior_failure_for_tool || repair_repeated {
            *synchronous_repair_interventions += 1;
            *repair_escalated = true;
            telemetry.insert(
                "repair_loop_escalated".to_string(),
                serde_json::Value::Bool(true),
            );
            telemetry.insert(
                "synchronous_repair_interventions".to_string(),
                serde_json::json!(*synchronous_repair_interventions),
            );
            content.push_str(
                "\n[HARNESS REPAIR INTERVENTION: Inline verification or repeated tool failure detected. Do NOT repeat the identical arguments. Fix the exact compiler/verification diagnostics above before finishing the turn.]",
            );
        }
    } else {
        telemetry.remove("unresolved_paper_code_warnings");
        if let Some(rejected_args) = failed_tool_calls.remove(&call.name) {
            let chosen_str = call.arguments.to_string();
            let (dpo_quality_metrics, dpo_quality_gate_passed) =
                evaluate_turn_quality_and_gate_dpo(user_message, &chosen_str, Some(&rejected_args));
            telemetry.insert(
                "dpo_chosen_quality_score".to_string(),
                serde_json::json!(dpo_quality_metrics.quality_score),
            );
            telemetry.insert(
                "dpo_quality_gate_passed".to_string(),
                serde_json::Value::Bool(dpo_quality_gate_passed),
            );
            let mut dpo_record =
                vox_corpus::training::contract::TrainingRecordV2::new_for_organic_spoke(
                    classified_spoke,
                    user_message,
                    format!("tool_repair:{}", call.name),
                    chosen_str,
                    vox_corpus::training::contract::OracleReceipt {
                        spoke: classified_spoke.to_core_spoke(),
                        passed: true,
                        stage: "live_harness_auto_repair".to_string(),
                        diagnostics: Vec::new(),
                        exit_code: Some(0),
                    },
                    vox_corpus::training::contract::RecordProvenance {
                        origin: "live_harness_auto_repair".to_string(),
                        source_id: session_id.unwrap_or("anonymous_turn").to_string(),
                        task_family: format!("{}:{}", classified_spoke.as_str(), call.name),
                        difficulty: 7,
                    },
                );
            dpo_record.rejected_response = Some(rejected_args);
            *auto_dpo_pairs_harvested += 1;
            telemetry.insert(
                "auto_dpo_pairs_harvested".to_string(),
                serde_json::json!(*auto_dpo_pairs_harvested),
            );
            telemetry.insert(
                "last_auto_dpo_spoke".to_string(),
                serde_json::Value::String(
                    dpo_record.effective_organic_spoke().as_str().to_string(),
                ),
            );
            if let Ok(dpo_metadata) = serde_json::to_value(&dpo_record) {
                let seq = *trace_seq;
                if let Some(sid) = session_id.filter(|s| !s.trim().is_empty())
                    && crate::trace_log::emit_trace_label_seq(
                        state,
                        sid,
                        turn_id,
                        trace_id,
                        Some(seq),
                        "harness",
                        crate::trace_log::TraceLabel {
                            target_event_id: tool_result_event_id,
                            signal: "auto_dpo_repair".to_string(),
                            value: "positive".to_string(),
                            source: "live_harness_auto_repair".to_string(),
                            confidence: 1.0,
                            metadata: Some(dpo_metadata),
                        },
                    )
                    .await
                    .is_some()
                {
                    *trace_seq += 1;
                    telemetry.insert(
                        "auto_dpo_persisted_to_db".to_string(),
                        serde_json::Value::Bool(true),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persisted_repair_breaker_trips_and_resets_through_repair_path() {
        let ws = tempfile::tempdir().unwrap();
        let call = vox_actor_runtime::llm::EgressToolCall {
            id: "c1".into(),
            name: "vox_edit_file".into(),
            arguments: serde_json::json!({ "path": "./src/broken.vox" }),
        };
        let mut tel = std::collections::HashMap::new();
        for i in 1..=crate::breaker_state::DEFAULT_TRIP_AFTER {
            let mut content = String::from("error[E0001]");
            consult_persisted_repair_breaker(Some(ws.path()), &call, true, &mut content, &mut tel);
            assert_eq!(tel["repair_breaker_failures"], serde_json::json!(i));
            let open = i >= crate::breaker_state::DEFAULT_TRIP_AFTER;
            assert_eq!(
                content.contains("REPAIR CIRCUIT BREAKER OPEN"),
                open,
                "attempt {i}"
            );
        }
        let store = crate::breaker_state::BreakerStore::default_store();
        let key = ws.path().display().to_string();
        assert!(
            store.check(&key, "src/broken.vox").open,
            "persisted to feedback-loop-state.json"
        );
        // A clean result closes it; non-edit tools never touch the store.
        let mut content = String::new();
        consult_persisted_repair_breaker(Some(ws.path()), &call, false, &mut content, &mut tel);
        assert_eq!(store.check(&key, "src/broken.vox").failures, 0);
        let read = vox_actor_runtime::llm::EgressToolCall {
            name: "vox_read_file".into(),
            ..call
        };
        consult_persisted_repair_breaker(Some(ws.path()), &read, true, &mut content, &mut tel);
        assert_eq!(store.check(&key, "src/broken.vox").failures, 0);
    }

    #[test]
    fn mutating_and_unknown_tools_are_not_memoizable() {
        for name in [
            "vox_spawn_agent",
            "vox_submit_task",
            "vox_resolve_approval",
            "vox_apply_structured_edit",
            "vox_generate_code",
            "definitely_not_a_registered_tool",
        ] {
            assert!(
                !is_read_only_memoizable(name),
                "{name} must not be memoized"
            );
        }
    }

    #[test]
    fn read_eligible_registry_tools_are_memoizable() {
        let entry = TOOL_REGISTRY
            .iter()
            .find(|e| {
                e.http_read_role_eligible
                    && !crate::scope_guard::WRITE_TOOLS.contains(&e.name)
                    && !matches!(
                        e.name,
                        "vox_spawn_agent" | "vox_submit_task" | "vox_resolve_approval"
                    )
            })
            .expect("registry has at least one read-eligible tool");
        assert!(is_read_only_memoizable(entry.name));
    }
}

#[cfg(test)]
mod triage_wired_tests {
    use super::*;
    use serde_json::json;

    fn call(
        id: &str,
        name: &str,
        args: serde_json::Value,
    ) -> vox_actor_runtime::llm::EgressToolCall {
        vox_actor_runtime::llm::EgressToolCall {
            id: id.into(),
            name: name.into(),
            arguments: args,
        }
    }

    async fn run(
        state: &ServerState,
        c: &vox_actor_runtime::llm::EgressToolCall,
        attempts: &mut SchemaShieldAttempts,
    ) -> serde_json::Value {
        let mut par = 0usize;
        let mut tel = std::collections::HashMap::new();
        let out = dispatch_tool_calls_batch(
            state,
            Some("s"),
            Some("t"),
            None,
            std::slice::from_ref(c),
            &std::collections::HashMap::new(),
            &mut par,
            &mut tel,
            attempts,
        )
        .await;
        serde_json::from_str(out[0].0.as_ref().expect("Ok envelope")).expect("json")
    }

    /// `TRIAGE-05`: drifted args -> repair card, exactly one retry, then terminal; a valid call clears the budget.
    #[tokio::test]
    async fn drifted_call_gets_one_repair_card_then_terminal_reject() {
        let state = ServerState::new_test().await;
        let mut attempts = SchemaShieldAttempts::new();
        let bad = call(
            "1",
            "vox_oratio_transcribe",
            json!({"peth": "audio/test.wav"}),
        );
        let first = run(&state, &bad, &mut attempts).await;
        assert_eq!(first["schema_version"], "schema_shield.v1");
        assert_eq!(first["terminal"], false);
        assert_eq!(attempts.get("vox_oratio_transcribe"), Some(&1));
        let second = run(&state, &bad, &mut attempts).await;
        assert_eq!(second["terminal"], true);
        assert_eq!(second["repair_attempt"], 1);
        // Budget stays spent: a third drifted call is still terminal, not a fresh repair card.
        let third = run(&state, &bad, &mut attempts).await;
        assert_eq!(third["terminal"], true);
    }

    #[test]
    fn schemashield_outcome_clears_budget_on_non_card_result() {
        let mut attempts = SchemaShieldAttempts::new();
        attempts.insert("t".into(), 1);
        record_schemashield_outcome(&mut attempts, "t", r#"{"success":true,"data":{}}"#);
        assert!(attempts.is_empty());
    }

    /// `TRIAGE-01`: CLI tool results are pruned and the raw output is tee'd under the tee dir.
    #[test]
    fn cli_tool_result_is_pruned_and_tee_written() {
        assert_eq!(
            cli_command_for("vox_terminal_exec", &json!({"command": "cargo test"})).as_deref(),
            Some("cargo test")
        );
        assert!(cli_command_for("vox_read_file", &json!({})).is_none());
        let mut noisy = String::new();
        for i in 0..60 {
            noisy.push_str(&format!("   Compiling crate-{i} v0.1.0\n"));
        }
        noisy.push_str("error[E0308]: mismatched types\n");
        let body = json!({"success": true, "data": {"stdout": noisy, "exit_code": 1}}).to_string();
        let tee = std::env::temp_dir().join(format!("vox-triage01-wired-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tee);
        let out = prune_cli_tool_result("cargo build", &body, &tee);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        let stdout = v["data"]["stdout"].as_str().unwrap();
        assert!(!stdout.contains("Compiling"));
        assert!(stdout.contains("error[E0308]") && stdout.contains("[raw output saved:"));
        assert_eq!(v["data"]["exit_code"], 1);
        assert_eq!(std::fs::read_dir(&tee).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&tee);
    }

    /// `TRIAGE-02`: compiler error diagnostics in a tool result gain compact repair cards.
    #[test]
    fn compiler_diagnostics_gain_repair_cards() {
        use vox_compiler::typeck::diagnostics::{Diagnostic, VoxCompilerDiagnosticPayload, codes};
        let src = "let x: int = \"bad\"";
        let diag = Diagnostic::error(
            "Type mismatch".into(),
            vox_compiler::ast::span::Span { start: 4, end: 8 },
            src,
        )
        .with_code(codes::TYPES_TYPE_MISMATCH);
        let payload = VoxCompilerDiagnosticPayload::from_diagnostic(&diag, "a.vox", src);
        let body = json!({"success": true, "data": {"diagnostics": [payload]}}).to_string();
        let out = attach_compiler_repair_cards(&body).expect("cards attached");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            v["data"]["repair_cards"][0]["error_code"],
            "vox/types/type-mismatch"
        );
        assert!(attach_compiler_repair_cards(r#"{"data":{"x":1}}"#).is_none());
    }

    #[tokio::test]
    async fn resolve_call_effective_repo_respects_selectors_and_rejects_invalid() {
        let state = ServerState::new_test().await;
        let fallback = resolve_call_effective_repo(&state, "vox_read_file", &json!({"path": "a"}))
            .expect("fallback ok");
        assert_eq!(fallback.repository_id, state.repository.repository_id);
        let err = resolve_call_effective_repo(
            &state,
            "vox_read_file",
            &json!({"repository_id": "nonexistent-repo-id-f09"}),
        );
        assert!(err.is_err(), "F09: unknown selector must fail closed");
    }

    #[tokio::test]
    async fn tool_call_lifecycle_events_emit_start_and_completion_metadata() {
        let state = ServerState::new_test().await;
        let mut rx = state.orchestrator.event_bus().subscribe();
        let eff_repo = crate::effective_repo::EffectiveRepoContext {
            project_id: Some("proj-obs".to_string()),
            repository_id: "repo-obs".to_string(),
            repo_root: state.repository.root.clone(),
            access_mode:
                vox_orchestrator_types::project_capsule::CapsuleRepoMode::WorkspaceIsolated,
            scoped_instructions: String::new(),
            pinned_kb_shards: Vec::new(),
        };
        emit_tool_call_lifecycle_event(
            &state,
            "started",
            "vox_git_status",
            Some("sess-obs"),
            &eff_repo,
            None,
        );
        emit_tool_call_lifecycle_event(
            &state,
            "completed",
            "vox_git_status",
            Some("sess-obs"),
            &eff_repo,
            Some(true),
        );
        let ev1 = rx.recv().await.expect("start event");
        let ev2 = rx.recv().await.expect("completed summary event");
        let ev3 = rx.recv().await.expect("tool_call_dispatched event");
        match ev1.kind {
            vox_orchestrator::events::AgentEventKind::MessageSent { summary, .. } => {
                let v: serde_json::Value = serde_json::from_str(&summary).unwrap();
                assert_eq!(v["event"], "tool_call_started");
                assert_eq!(v["tool_name"], "vox_git_status");
                assert_eq!(v["session_id"], "sess-obs");
                assert_eq!(v["project_id"], "proj-obs");
                assert_eq!(v["repository_id"], "repo-obs");
                assert_eq!(v["status"], "started");
            }
            other => panic!("expected MessageSent start event, got {other:?}"),
        }
        match ev2.kind {
            vox_orchestrator::events::AgentEventKind::MessageSent { summary, .. } => {
                let v: serde_json::Value = serde_json::from_str(&summary).unwrap();
                assert_eq!(v["event"], "tool_call_completed");
                assert_eq!(v["status"], "ok");
                assert_eq!(v["ok"], true);
            }
            other => panic!("expected MessageSent completion event, got {other:?}"),
        }
        match ev3.kind {
            vox_orchestrator::events::AgentEventKind::ToolCallDispatched {
                tool_name, ok, ..
            } => {
                assert_eq!(tool_name, "vox_git_status");
                assert!(ok);
            }
            other => panic!("expected ToolCallDispatched event, got {other:?}"),
        }
    }
}
