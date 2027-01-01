//! Agent Q&A and bulletin-board MCP tools built on the orchestrator QA router.
//!
//! Questions carry correlation ids; answers and broadcasts are published for other agents to observe.

use serde::{Deserialize, Serialize};

use crate::params::ToolResult;
use crate::server_state::ServerState;
use vox_actor_runtime::prompt_canonical;
use vox_orchestrator::{AgentId, MessageGateway};

const REM_QA_LOCK: &str = "Retry; persistent poisoned-lock errors usually need an MCP restart.";
const REM_QA_CORRELATION: &str = "Use the correlation id returned by `ask_agent`, or list `pending_questions` for the target agent.";

/// MCP arguments: direct question from `from_agent` to `to_agent` (canonicalized prompt text).
#[derive(Debug, Deserialize)]
pub struct AskAgentParams {
    /// Asking agent id.
    pub from_agent: u64,
    /// Target agent id.
    pub to_agent: u64,
    /// Question body (canonicalized before routing).
    pub question: String,
}

/// MCP arguments: satisfy a pending question by `correlation_id`.
#[derive(Debug, Deserialize)]
pub struct AnswerQuestionParams {
    /// Id returned by [`ask_agent`].
    pub correlation_id: u64,
    /// Answer text published to the bulletin board.
    pub answer: String,
    /// Answering agent id for bulletin / event metadata (default `0` = unknown).
    #[serde(default)]
    pub from_agent: u64,
}

/// MCP arguments: list outstanding questions addressed to this agent.
#[derive(Debug, Deserialize)]
pub struct PendingQuestionsParams {
    /// Agent whose inbox is listed.
    pub agent_id: u64,
}

/// MCP arguments: fan-out bulletin message from one agent to all subscribers.
#[derive(Debug, Deserialize)]
pub struct BroadcastParams {
    /// Originating agent id.
    pub from_agent: u64,
    /// Broadcast body (canonicalized).
    pub message: String,
}

/// JSON row for each pending question returned by [`pending_questions`].
#[derive(Debug, Serialize)]
pub struct PendingQuestionResponse {
    /// Correlation id for answering.
    pub correlation_id: u64,
    /// Original question text.
    pub question: String,
}

/// Post a canonicalized question, register it in the QA router, and emit a bulletin event.
///
/// When `to_agent == 0` (the human operator console), consults the live attention/interruption
/// policy BEFORE acquiring the `qa_router` write lock. Suppressed questions are auto-answered,
/// recorded as `0 ms` + `Surface::Withheld`, published on the bulletin, sent back as an A2A
/// reply (when `from_agent != 0`), and pushed onto `steered_prompts` only when the sender has
/// a mapped `agent_session_id`. Admitted questions debit attention and register as `Surface::NeedsYou`.
pub async fn ask_agent(state: &ServerState, params: AskAgentParams) -> String {
    let orch = &state.orchestrator;
    let question = prompt_canonical::canonicalize_simple(&params.question);

    if params.to_agent == 0 {
        let sender_session_id = orch
            .status()
            .agents
            .into_iter()
            .find(|a| a.id == AgentId(params.from_agent))
            .and_then(|a| a.agent_session_id)
            .filter(|s| !s.trim().is_empty());
        let (live_attention_enabled, _, live_interrupt_cost_ms) = state.live_attention_config();
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if live_attention_enabled {
            let att_snap = {
                let bm = orch.budget_manager_handle();
                vox_orchestrator::sync_lock::rw_read(&*bm).attention_snapshot()
            };
            let backlog = crate::attention_policy::pending_backlog_for_session_async(
                state,
                sender_session_id.as_deref(),
            )
            .await;
            let trust =
                crate::attention_policy::trust_for_session(state, sender_session_id.as_deref());
            let signals = crate::attention_policy::a2a_escalation_signals(
                &vox_orchestrator::A2AMessageType::HelpRequest,
                &question,
                backlog,
                trust,
                live_interrupt_cost_ms,
            );
            let decision = crate::attention_policy::evaluate_with_state(state, &signals, &att_snap);
            let is_deferred = !matches!(
                decision,
                vox_orchestrator::InterruptionDecision::ProceedAutonomously { .. }
            );
            match decision {
                vox_orchestrator::InterruptionDecision::ProceedAutonomously { reason }
                | vox_orchestrator::InterruptionDecision::DeferUntilCheckpoint { reason }
                | vox_orchestrator::InterruptionDecision::BatchWithExistingPrompt { reason } => {
                    let auto_answer = format!(
                        "[AUTONOMOUS CONTINUATION: operator attention is gated ({reason}). Proceed autonomously on reversible workspace actions, apply sensible defaults, and stop only for safety floors or irreversible/high-risk actions.]"
                    );
                    let corr_id = {
                        let q_router = orch.qa_router_handle();
                        let q_guard = match crate::sync_poison::poison_rw_write(
                            q_router.write(),
                            "qa router",
                        ) {
                            Ok(g) => g,
                            Err(e) => {
                                return ToolResult::<String>::err_with_remediation(
                                    e.to_string(),
                                    REM_QA_LOCK,
                                )
                                .to_json();
                            }
                        };
                        let cid =
                            q_guard.ask(AgentId(params.from_agent), AgentId(0), question.clone());
                        let _ = q_guard.answer(cid, &auto_answer);
                        cid
                    };
                    state.record_attention_event(vox_orchestrator::AttentionEvent {
                        agent_id: AgentId(params.from_agent),
                        task_id: None,
                        event_type: if is_deferred {
                            vox_orchestrator::AttentionEventType::PolicyDeferred
                        } else {
                            vox_orchestrator::AttentionEventType::PolicyProceedAuto
                        },
                        tier: if is_deferred {
                            vox_orchestrator::ApprovalTier::Confirm
                        } else {
                            vox_orchestrator::ApprovalTier::AutoApprove
                        },
                        cost_ms: 0,
                        outcome: vox_orchestrator::ApprovalOutcome::AutoApproved,
                        trust_score_at_time: trust,
                        effective_complexity: (question.len() as f64 / 120.0).clamp(0.0, 10.0),
                        decision_entropy_bits: signals.expected_information_gain_bits,
                        timestamp_ms: now_ms,
                        channel: Some("vox_ask_agent".to_string()),
                        policy_reason: Some(reason.clone()),
                    });
                    state.feedback().register(
                        vox_orchestrator::feedback::FeedbackKind::Clarification,
                        question.clone(),
                        vec![],
                        vec![],
                        None,
                        signals.expected_information_gain_bits,
                        0,
                        vox_orchestrator::feedback::Surface::Withheld,
                        sender_session_id.clone(),
                        Some(AgentId(params.from_agent)),
                        now_ms,
                        Some(serde_json::json!({
                            "channel": "vox_ask_agent",
                            "correlation_id": corr_id.0,
                            "auto_steered": true,
                        })),
                    );
                    let bus = orch.event_bus().clone();
                    MessageGateway::publish_bulletin_inter_agent(
                        orch.bulletin(),
                        &bus,
                        vox_orchestrator::types::AgentMessage::Question {
                            from: AgentId(params.from_agent),
                            to: AgentId(0),
                            question,
                            correlation_id: vox_orchestrator::types::CorrelationId(corr_id.0),
                        },
                    );
                    MessageGateway::publish_bulletin_inter_agent(
                        orch.bulletin(),
                        &bus,
                        vox_orchestrator::types::AgentMessage::Answer {
                            from: AgentId(0),
                            to: AgentId(params.from_agent),
                            answer: auto_answer.clone(),
                            correlation_id: vox_orchestrator::types::CorrelationId(corr_id.0),
                        },
                    );
                    if params.from_agent != 0 {
                        let _ = orch.send_a2a(
                            AgentId(0),
                            AgentId(params.from_agent),
                            vox_orchestrator::A2AMessageType::ProgressUpdate,
                            auto_answer.clone(),
                        );
                    }
                    if let Some(ref sid) = sender_session_id {
                        state
                            .steered_prompts
                            .lock()
                            .entry(sid.clone())
                            .or_default()
                            .push(auto_answer.clone());
                    }
                    return ToolResult::ok(format!(
                        "Question auto-answered with correlation ID: {} — {}",
                        corr_id.0, auto_answer
                    ))
                    .to_json();
                }
                vox_orchestrator::InterruptionDecision::InterruptNow {
                    scaled_cost_ms,
                    reason,
                    ..
                } => {
                    let corr_id = {
                        let q_router = orch.qa_router_handle();
                        let q_guard = match crate::sync_poison::poison_rw_write(
                            q_router.write(),
                            "qa router",
                        ) {
                            Ok(g) => g,
                            Err(e) => {
                                return ToolResult::<String>::err_with_remediation(
                                    e.to_string(),
                                    REM_QA_LOCK,
                                )
                                .to_json();
                            }
                        };
                        q_guard.ask(AgentId(params.from_agent), AgentId(0), question.clone())
                    };
                    let q_key = format!("qa:{}", params.from_agent);
                    state.record_clarification_interrupt(
                        &q_key,
                        scaled_cost_ms,
                        vox_orchestrator::AttentionEvent {
                            agent_id: AgentId(params.from_agent),
                            task_id: None,
                            event_type: vox_orchestrator::AttentionEventType::A2AInterrupt,
                            tier: vox_orchestrator::ApprovalTier::Confirm,
                            cost_ms: scaled_cost_ms,
                            outcome: vox_orchestrator::ApprovalOutcome::Approved,
                            trust_score_at_time: trust,
                            effective_complexity: (question.len() as f64 / 120.0).clamp(0.0, 10.0),
                            decision_entropy_bits: signals.expected_information_gain_bits,
                            timestamp_ms: now_ms,
                            channel: Some("vox_ask_agent".to_string()),
                            policy_reason: Some(reason),
                        },
                    );
                    state.feedback().register(
                        vox_orchestrator::feedback::FeedbackKind::Clarification,
                        question.clone(),
                        vec![],
                        vec![],
                        None,
                        signals.expected_information_gain_bits,
                        scaled_cost_ms,
                        vox_orchestrator::feedback::Surface::NeedsYou,
                        sender_session_id,
                        Some(AgentId(params.from_agent)),
                        now_ms,
                        Some(serde_json::json!({
                            "channel": "vox_ask_agent",
                            "correlation_id": corr_id.0,
                            "auto_steered": false,
                        })),
                    );
                    let msg = vox_orchestrator::types::AgentMessage::Question {
                        from: AgentId(params.from_agent),
                        to: AgentId(0),
                        question,
                        correlation_id: vox_orchestrator::types::CorrelationId(corr_id.0),
                    };
                    let bus = orch.event_bus().clone();
                    MessageGateway::publish_bulletin_inter_agent(orch.bulletin(), &bus, msg);
                    return ToolResult::ok(format!(
                        "Question posted with correlation ID: {}",
                        corr_id.0
                    ))
                    .to_json();
                }
                vox_orchestrator::InterruptionDecision::RequireHumanBeforeContinue {
                    reason,
                    scaled_cost_ms,
                } => {
                    let cost_ms = scaled_cost_ms.max(1);
                    let corr_id = {
                        let q_router = orch.qa_router_handle();
                        let q_guard = match crate::sync_poison::poison_rw_write(
                            q_router.write(),
                            "qa router",
                        ) {
                            Ok(g) => g,
                            Err(e) => {
                                return ToolResult::<String>::err_with_remediation(
                                    e.to_string(),
                                    REM_QA_LOCK,
                                )
                                .to_json();
                            }
                        };
                        q_guard.ask(AgentId(params.from_agent), AgentId(0), question.clone())
                    };
                    let q_key = format!("qa:{}", params.from_agent);
                    state.record_clarification_interrupt(
                        &q_key,
                        cost_ms,
                        vox_orchestrator::AttentionEvent {
                            agent_id: AgentId(params.from_agent),
                            task_id: None,
                            event_type: vox_orchestrator::AttentionEventType::A2AInterrupt,
                            tier: vox_orchestrator::ApprovalTier::Review,
                            cost_ms,
                            outcome: vox_orchestrator::ApprovalOutcome::Approved,
                            trust_score_at_time: trust,
                            effective_complexity: (question.len() as f64 / 120.0).clamp(0.0, 10.0),
                            decision_entropy_bits: signals.expected_information_gain_bits,
                            timestamp_ms: now_ms,
                            channel: Some("vox_ask_agent".to_string()),
                            policy_reason: Some(reason),
                        },
                    );
                    state.feedback().register(
                        vox_orchestrator::feedback::FeedbackKind::Clarification,
                        question.clone(),
                        vec![],
                        vec![],
                        None,
                        signals.expected_information_gain_bits,
                        cost_ms,
                        vox_orchestrator::feedback::Surface::NeedsYou,
                        sender_session_id,
                        Some(AgentId(params.from_agent)),
                        now_ms,
                        Some(serde_json::json!({
                            "channel": "vox_ask_agent",
                            "correlation_id": corr_id.0,
                            "auto_steered": false,
                        })),
                    );
                    let msg = vox_orchestrator::types::AgentMessage::Question {
                        from: AgentId(params.from_agent),
                        to: AgentId(0),
                        question,
                        correlation_id: vox_orchestrator::types::CorrelationId(corr_id.0),
                    };
                    let bus = orch.event_bus().clone();
                    MessageGateway::publish_bulletin_inter_agent(orch.bulletin(), &bus, msg);
                    return ToolResult::ok(format!(
                        "Question posted with correlation ID: {}",
                        corr_id.0
                    ))
                    .to_json();
                }
            }
        }
    }

    let q_router = orch.qa_router_handle();
    let q_guard = match crate::sync_poison::poison_rw_write(q_router.write(), "qa router") {
        Ok(g) => g,
        Err(e) => {
            return ToolResult::<String>::err_with_remediation(e.to_string(), REM_QA_LOCK)
                .to_json();
        }
    };
    let corr_id = q_guard.ask(
        AgentId(params.from_agent),
        AgentId(params.to_agent),
        question.clone(),
    );

    let msg = vox_orchestrator::types::AgentMessage::Question {
        from: AgentId(params.from_agent),
        to: AgentId(params.to_agent),
        question,
        correlation_id: vox_orchestrator::types::CorrelationId(corr_id.0),
    };
    let bus = orch.event_bus().clone();
    MessageGateway::publish_bulletin_inter_agent(orch.bulletin(), &bus, msg);

    ToolResult::ok(format!(
        "Question posted with correlation ID: {}",
        corr_id.0
    ))
    .to_json()
}

/// Record an answer for `correlation_id` and publish an `AgentMessage::Answer` bulletin (best-effort answerer id).
pub async fn answer_question(state: &ServerState, params: AnswerQuestionParams) -> String {
    let orch = &state.orchestrator;

    let answer = params.answer.clone();
    let corr_id = vox_orchestrator::types::CorrelationId(params.correlation_id);
    let q_router = orch.qa_router_handle();
    let q_guard = match crate::sync_poison::poison_rw_write(q_router.write(), "qa router") {
        Ok(g) => g,
        Err(e) => {
            return ToolResult::<String>::err_with_remediation(e.to_string(), REM_QA_LOCK)
                .to_json();
        }
    };
    match q_guard.answer(corr_id, &answer) {
        Some(original_asker) => {
            let answerer = AgentId(params.from_agent);
            let msg = vox_orchestrator::types::AgentMessage::Answer {
                from: answerer,
                to: original_asker,
                answer,
                correlation_id: corr_id,
            };
            let bus = orch.event_bus().clone();
            MessageGateway::publish_bulletin_inter_agent(orch.bulletin(), &bus, msg);
            ToolResult::ok(format!(
                "Answer posted for correlation ID: {}",
                params.correlation_id
            ))
            .to_json()
        }
        None => ToolResult::<String>::err_with_remediation(
            format!(
                "No pending question found for correlation ID: {}",
                params.correlation_id
            ),
            REM_QA_CORRELATION,
        )
        .to_json(),
    }
}

/// Return JSON array of `{ correlation_id, question }` tuples awaiting this agent.
pub async fn pending_questions(state: &ServerState, params: PendingQuestionsParams) -> String {
    let orch = &state.orchestrator;

    let q_router = orch.qa_router_handle();
    let read_guard = match crate::sync_poison::poison_rw_read(q_router.read(), "qa router") {
        Ok(g) => g,
        Err(e) => {
            return ToolResult::<String>::err_with_remediation(e.to_string(), REM_QA_LOCK)
                .to_json();
        }
    };
    let questions = read_guard.pending_questions(AgentId(params.agent_id));

    let result: Vec<PendingQuestionResponse> = questions
        .into_iter()
        .map(|(id, q)| PendingQuestionResponse {
            correlation_id: id.0,
            question: q,
        })
        .collect();

    ToolResult::ok(result).to_json()
}

/// Publish a canonicalized broadcast message on the orchestrator bulletin board.
pub async fn broadcast(state: &ServerState, params: BroadcastParams) -> String {
    let orch = &state.orchestrator;

    let message = prompt_canonical::canonicalize_simple(&params.message);
    let msg = vox_orchestrator::types::AgentMessage::Broadcast {
        from: AgentId(params.from_agent),
        message,
    };
    let bus = orch.event_bus().clone();
    MessageGateway::publish_bulletin_inter_agent(orch.bulletin(), &bus, msg);

    ToolResult::ok(format!(
        "Message broadcasted from agent: {}",
        params.from_agent
    ))
    .to_json()
}
