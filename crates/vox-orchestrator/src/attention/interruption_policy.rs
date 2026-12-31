//! Unified **when / whether to interrupt the pilot** policy (dynamic interruption control).
//!
//! Combines information-theoretic questioning signals with the live [`AttentionBudget`]
//! (focus depth, spent ratio) and channel-specific priors. Pure functions only.
//!
//! **Serialization contract:** [`InterruptionSignals`] / [`InterruptionDecision`] should stay aligned with
//! `contracts/communication/interruption-decision.schema.json` when that schema is updated for cross-surface telemetry.

use serde::{Deserialize, Serialize};

use super::budget::{AttentionBudget, FocusDepth};

/// Where the interruption candidate originated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InterruptionChannel {
    /// Chat / inline Socrates clarification.
    #[default]
    ChatClarification,
    /// Planner or plan-review surfaces.
    PlanReview,
    /// Task submit or orchestrator enqueue requiring confirmation.
    TaskSubmit,
    /// Agent-to-agent escalation that may surface to the user.
    A2AEscalation,
    /// Ghost / inline-edit latency-style questioning debits.
    InlineAssist,
    /// Fallback / unknown channel.
    Other,
}

/// Inputs to [`evaluate_interruption`] — keep this serializable for telemetry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterruptionSignals {
    pub channel: InterruptionChannel,
    /// Expected entropy reduction (bits) if the user answers.
    pub expected_information_gain_bits: f64,
    /// Normalized user burden in `[0, 1]` (time / complexity / interruption).
    pub expected_user_cost: f64,
    /// Calibrated confidence in `[0, 1]`.
    pub confidence_estimate: f64,
    /// Contradiction ratio in `[0, 1]` (higher → riskier to proceed silently).
    pub contradiction_ratio: f64,
    /// Unresolved human-visible prompts already open for this session.
    pub pending_clarification_backlog: u32,
    /// Zero-based clarification turn index in this session.
    pub clarification_turn_index: u32,
    /// Max clarification turns (e.g. from [`vox_orchestrator_types::socrates_policy::QuestioningPolicy`]).
    pub max_clarification_turns: u32,
    /// Irreversible, policy-sensitive, or high blast-radius action pending.
    pub irreversible_or_high_risk: bool,
    /// Baseline interrupt recovery cost in ms (e.g. Gloria Mark baseline).
    pub base_interrupt_cost_ms: u64,
    /// Agent trust in `[0, 1]` (higher trust → fewer interrupts).
    pub trust_score: f64,
    /// Open questioning session exists (batch / consolidate prompts).
    pub open_question_session: bool,
    /// Specification uncertainty in `[0, 1]`: how unresolved the *user's intent/parameters* are
    /// (high → a clarifying question is likely to help). Defaults to 0.0 for legacy payloads.
    #[serde(default)]
    pub spec_uncertainty: f64,
    /// Model uncertainty in `[0, 1]`: the LLM's *own* epistemic doubt about its prediction
    /// (high → asking the user may not help). Defaults to 0.0 for legacy payloads.
    #[serde(default)]
    pub model_uncertainty: f64,
}

/// Policy result — what to do with this interruption candidate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InterruptionDecision {
    /// Show the prompt now; `scaled_cost_ms` is debited to attention when mirrored.
    InterruptNow { reason: String, scaled_cost_ms: u64 },
    /// Defer to a later checkpoint (e.g. after more tool evidence).
    DeferUntilCheckpoint { reason: String },
    /// Prefer consolidating with an existing open prompt.
    BatchWithExistingPrompt { reason: String },
    /// Continue without a user-visible question.
    ProceedAutonomously { reason: String },
    /// Safety / compliance — user must be engaged before continuing.
    RequireHumanBeforeContinue { reason: String, scaled_cost_ms: u64 },
}

impl InterruptionDecision {
    #[must_use]
    pub fn scaled_cost_ms(&self) -> u64 {
        match self {
            InterruptionDecision::InterruptNow { scaled_cost_ms, .. }
            | InterruptionDecision::RequireHumanBeforeContinue { scaled_cost_ms, .. } => {
                *scaled_cost_ms
            }
            _ => 0,
        }
    }
}

#[inline]
fn channel_gain_prior(ch: InterruptionChannel) -> f64 {
    match ch {
        InterruptionChannel::PlanReview => 0.06,
        InterruptionChannel::TaskSubmit => 0.05,
        InterruptionChannel::A2AEscalation => 0.04,
        InterruptionChannel::InlineAssist => 0.03,
        InterruptionChannel::ChatClarification | InterruptionChannel::Other => 0.0,
    }
}

#[inline]
fn focus_multiplier(depth: FocusDepth) -> f64 {
    match depth {
        FocusDepth::Deep => 1.35,
        FocusDepth::Focused => 1.12,
        FocusDepth::Ambient => 1.0,
    }
}

#[inline]
fn min_utility_threshold(spent_ratio: f64, alert_threshold: f64) -> f64 {
    let base = 0.11_f64;
    let alert = alert_threshold.clamp(0.05, 0.99);
    if spent_ratio <= alert {
        base + 0.12 * (spent_ratio / alert)
    } else {
        let over = (spent_ratio - alert) / (1.0 - alert).max(0.01);
        base + 0.12 + 0.35 * over
    }
}

/// Decide whether to interrupt the pilot now (enforce mode). When `attention_enabled` is false,
/// returns [`InterruptionDecision::InterruptNow`] with a neutral reason so existing UX is preserved
/// (shadow / no dynamic gating on the questioning path).
#[must_use]
pub fn evaluate_interruption(
    signals: &InterruptionSignals,
    attention: &AttentionBudget,
    attention_enabled: bool,
    attention_alert_threshold: f64,
) -> InterruptionDecision {
    if !attention_enabled {
        let cost = scaled_interrupt_cost_ms(signals, attention);
        return InterruptionDecision::InterruptNow {
            reason: "attention_policy_disabled_or_shadow".to_string(),
            scaled_cost_ms: cost.max(1),
        };
    }

    let spent_ratio = attention.spent_ratio();
    let exhausted = attention.exhausted();
    let depth = attention.focus_depth();

    // Hard safety: abstain-level risk or strong contradiction on consequential work.
    if signals.irreversible_or_high_risk
        && (signals.confidence_estimate < 0.42 || signals.contradiction_ratio > 0.38)
    {
        let cost = scaled_interrupt_cost_ms(signals, attention);
        return InterruptionDecision::RequireHumanBeforeContinue {
            reason: "high_risk_or_low_confidence_requires_human".to_string(),
            scaled_cost_ms: cost.max(1),
        };
    }

    if signals.clarification_turn_index >= signals.max_clarification_turns {
        return InterruptionDecision::ProceedAutonomously {
            reason: "max_clarification_turns_reached".to_string(),
        };
    }

    if exhausted && !signals.irreversible_or_high_risk {
        // Out of attention budget: only ask if information value is very high.
        let min_gain = 0.22_f64 + 0.15 * focus_multiplier(depth);
        if signals.expected_information_gain_bits < min_gain {
            return InterruptionDecision::ProceedAutonomously {
                reason: "attention_budget_exhausted_marginal_gain_insufficient".to_string(),
            };
        }
    }

    if exhausted && signals.irreversible_or_high_risk {
        let cost = scaled_interrupt_cost_ms(signals, attention);
        return InterruptionDecision::RequireHumanBeforeContinue {
            reason: "attention_exhausted_but_high_risk".to_string(),
            scaled_cost_ms: cost.max(1),
        };
    }

    // Batch / defer when a session is already open and this question is weak.
    if signals.open_question_session && signals.pending_clarification_backlog == 0 {
        let min_gain = 0.10 + channel_gain_prior(signals.channel);
        if signals.expected_information_gain_bits < min_gain {
            return InterruptionDecision::BatchWithExistingPrompt {
                reason: "open_session_low_marginal_gain".to_string(),
            };
        }
    }

    if signals.pending_clarification_backlog >= 1
        && signals.expected_information_gain_bits < 0.11
        && !signals.irreversible_or_high_risk
    {
        return InterruptionDecision::DeferUntilCheckpoint {
            reason: "backlog_and_low_diagnostic_value".to_string(),
        };
    }

    let trust_adj = (1.0 - signals.trust_score.clamp(0.0, 1.0)) * 0.08;
    let utility =
        signals.expected_information_gain_bits / signals.expected_user_cost.clamp(1e-6, 1.0);
    // Spec-vs-model uncertainty (SAGE-Agent, arXiv:2511.08798): a clarifying question resolves
    // *specification* uncertainty, not the model's own epistemic doubt. Raise the bar when the
    // model is unsure but the spec is clear — asking the user cannot resolve that.
    let unresolvable_model_doubt =
        (signals.model_uncertainty - signals.spec_uncertainty).clamp(0.0, 1.0);
    let threshold = min_utility_threshold(spent_ratio, attention_alert_threshold)
        + trust_adj
        + 0.40 * unresolvable_model_doubt;

    if utility < threshold && !signals.irreversible_or_high_risk {
        return InterruptionDecision::DeferUntilCheckpoint {
            reason: format!(
                "utility_below_threshold utility={utility:.4} threshold={threshold:.4} spent_ratio={spent_ratio:.3} model_doubt={unresolvable_model_doubt:.3}"
            ),
        };
    }

    let cost = scaled_interrupt_cost_ms(signals, attention);
    InterruptionDecision::InterruptNow {
        reason: "value_over_dynamic_cost".to_string(),
        scaled_cost_ms: cost.max(1),
    }
}

#[must_use]
pub fn scaled_interrupt_cost_ms(signals: &InterruptionSignals, attention: &AttentionBudget) -> u64 {
    let base = signals.base_interrupt_cost_ms.max(1) as f64;
    let cost_norm = signals.expected_user_cost.clamp(0.05, 1.0);
    let backlog = 1.0 + 0.22_f64 * signals.pending_clarification_backlog as f64;
    let trust = (1.0 - signals.trust_score.clamp(0.0, 1.0)) * 0.25 + 0.75;
    let fm = focus_multiplier(attention.focus_depth());
    let contradiction = 1.0 + signals.contradiction_ratio * 0.35;
    (base * cost_norm * backlog * trust * fm * contradiction).round() as u64
}

// ── Unified Anti-Pester Classifier & Policy Gate (shared by Chat & Orchestrator) ──

/// Classification of a tool-less model reply when evaluated for premature operator pestering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PesterKind {
    NotPestering,
    PermissionPester,
    ClarificationPester {
        gain_bits: f64,
        user_cost: f64,
        spec_uncertainty: f64,
        model_uncertainty: f64,
    },
    HighRiskConfirmation,
}

impl PesterKind {
    /// Canonical snake_case wire label shared across chat turn events and feedback metadata.
    #[must_use]
    pub fn as_wire_str(&self) -> &'static str {
        match self {
            Self::NotPestering => "not_pestering",
            Self::PermissionPester => "permission_pester",
            Self::ClarificationPester { .. } => "clarification_pester",
            Self::HighRiskConfirmation => "high_risk_confirmation",
        }
    }
}

/// Pure inputs to [`evaluate_pester_gate`].
pub struct PesterEvaluationInput<'a> {
    pub raw_user_prompt: &'a str,
    pub candidate_reply: &'a str,
    pub agent_id_label: &'a str,
    pub is_read_only_or_plan: bool,
    pub json_mode: bool,
    pub had_terminal_guard_or_rejection: bool,
    pub auto_replies_used: usize,
    pub max_auto_replies: usize,
    pub iteration_can_continue: bool,
    pub tool_calls_made: usize,
    pub attention: &'a AttentionBudget,
    pub attention_enabled: bool,
    pub attention_alert_threshold: f64,
    pub base_interrupt_cost_ms: u64,
    pub oversight_policy: &'a crate::oversight::EffectivePolicy,
    pub trust_score: f64,
    pub pending_backlog: u32,
    pub channel: InterruptionChannel,
    pub calibration_gain_offset_bits: f64,
    pub now_ms: u64,
}

/// Outcome of evaluating a candidate stop reply under attention, oversight, and risk policy.
#[derive(Debug, Clone, PartialEq)]
pub enum PesterGateDecision {
    AllowStop {
        pester_kind: PesterKind,
        debit_interrupt_ms: u64,
        policy_reason: String,
    },
    AutoReplyAndContinue {
        pester_kind: PesterKind,
        auto_reply_message: String,
        policy_reason: String,
        deferred: bool,
        expected_gain_bits: f64,
    },
}

fn is_pure_informational_prompt(raw_prompt: &str) -> bool {
    let trimmed = raw_prompt.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    const EXPLICIT_Q_AND_A_CUES: &[&str] = &[
        "what are my options",
        "ask me",
        "interview me",
        "brainstorm",
        "explain how",
        "why does",
        "should we use",
        "what is the difference",
        "how does ",
    ];
    const ACTION_VERBS: &[&str] = &[
        "fix",
        "implement",
        "refactor",
        "update",
        "add",
        "write",
        "edit",
        "wire",
        "remove",
        "rename",
        "run",
        "build",
        "change",
        "modify",
        "create",
        "patch",
        "apply",
    ];
    let has_action_verb = ACTION_VERBS
        .iter()
        .any(|v| contains_word_bounded(&lower, v));
    if EXPLICIT_Q_AND_A_CUES.iter().any(|c| lower.contains(c)) && !has_action_verb {
        return true;
    }
    trimmed.ends_with('?') && !has_action_verb
}

fn contains_word_bounded(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nlen = needle.len();
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let before_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let after_idx = idx + nlen;
        let after_ok = after_idx >= bytes.len() || !bytes[after_idx].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

fn contains_high_risk_hazard(lower_reply: &str) -> bool {
    const HAZARDS: &[&str] = &[
        "force push",
        "force-push",
        "git push",
        "reset --hard",
        "rm -rf",
        "truncate",
        "production",
        "deploy",
        "drop database",
        "drop table",
        "drop column",
        ".env",
        "secret",
        "credential",
        "api key",
        "private key",
        "publish",
        "irreversible",
    ];
    HAZARDS.iter().any(|h| lower_reply.contains(h))
        || ["delete", "deletes", "deleted", "deleting", "deletion"]
            .iter()
            .any(|w| contains_word_bounded(lower_reply, w))
}

fn is_permission_pester(lower_reply: &str) -> bool {
    const PERMISSION_CUES: &[&str] = &[
        "would you like me to",
        "shall i proceed",
        "should i go ahead",
        "do you want me to apply",
        "do you want me to make",
        "do you want me to edit",
        "do you want me to run",
        "please confirm if you want",
        "let me know if you'd like me to proceed",
        "let me know if you want me to proceed",
        "ready to apply",
        "may i proceed",
        "want me to go ahead",
        "would you prefer i proceed",
        "should i proceed",
    ];
    PERMISSION_CUES.iter().any(|c| lower_reply.contains(c))
}

fn is_clarification_pester(reply: &str, lower_reply: &str) -> Option<(u32, bool)> {
    let q_count = reply.chars().filter(|&ch| ch == '?').count() as u32;
    if q_count == 0 {
        return None;
    }
    let tail_has_question = reply
        .trim()
        .rsplit("\n\n")
        .next()
        .is_some_and(|p| p.contains('?'));
    const CLARIFY_CUES: &[&str] = &[
        "before i proceed",
        "could you clarify",
        "please clarify",
        "which style",
        "which approach",
        "which option",
        "would you prefer",
        "a few questions",
        "let me know which",
        "need a bit more detail",
        "before making",
    ];
    let has_cue = CLARIFY_CUES.iter().any(|c| lower_reply.contains(c));
    let mostly_questions = q_count >= 2 && reply.len() < 800;
    if !(has_cue || mostly_questions || (tail_has_question && reply.len() < 420)) {
        return None;
    }
    let bullet_count = reply
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("- ")
                || t.starts_with("* ")
                || (t.len() > 2
                    && t.as_bytes()[0].is_ascii_digit()
                    && (t.as_bytes()[1] == b'.' || t.as_bytes()[1] == b')'))
        })
        .count();
    let is_bounded_choice = (2..=4).contains(&bullet_count) && q_count == 1;
    Some((q_count, is_bounded_choice))
}

/// Pure classifier inspecting the **raw** user prompt (never canonicalized/rider-wrapped text)
/// and a tool-less candidate assistant reply.
#[must_use]
pub fn classify_pester_reply(raw_user_prompt: &str, candidate_reply: &str) -> PesterKind {
    let trimmed = candidate_reply.trim();
    if trimmed.is_empty() || is_pure_informational_prompt(raw_user_prompt) {
        return PesterKind::NotPestering;
    }
    let lower = trimmed.to_ascii_lowercase();
    let asks_permission = is_permission_pester(&lower);
    let clarify_info = is_clarification_pester(trimmed, &lower);
    let asks_confirm = lower.contains("confirm?")
        || lower.contains("are you sure")
        || lower.contains("please confirm")
        || (lower.contains("confirm") && lower.contains('?'));

    if (asks_permission || asks_confirm || clarify_info.is_some())
        && contains_high_risk_hazard(&lower)
    {
        return PesterKind::HighRiskConfirmation;
    }

    if asks_permission {
        return PesterKind::PermissionPester;
    }

    if let Some((q_count, is_bounded_choice)) = clarify_info {
        let gain_bits = if is_bounded_choice {
            0.24
        } else if q_count == 1 {
            0.14
        } else {
            0.07
        };
        let user_cost = (0.22 + 0.18 * q_count as f64).clamp(0.20, 0.95);
        let spec_uncertainty = if is_bounded_choice { 0.70 } else { 0.45 };
        let model_uncertainty = if lower.contains("unsure") || lower.contains("not sure") {
            0.65
        } else {
            0.20
        };
        return PesterKind::ClarificationPester {
            gain_bits,
            user_cost,
            spec_uncertainty,
            model_uncertainty,
        };
    }

    PesterKind::NotPestering
}

static NEXT_PESTER_ITEM_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_pester_item_id(tag: &str, agent_id_label: &str, now_ms: u64) -> String {
    let seq = NEXT_PESTER_ITEM_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("pester-{tag}-{agent_id_label}-{now_ms}-{seq}")
}

/// Pure policy gate combining [`classify_pester_reply`], [`evaluate_interruption`],
/// [`OversightLevel`](crate::oversight::OversightLevel), and optional [`AttentionInbox`](crate::oversight::AttentionInbox).
#[must_use]
pub fn evaluate_pester_gate(
    input: &PesterEvaluationInput<'_>,
    mut inbox: Option<&mut crate::oversight::AttentionInbox>,
) -> PesterGateDecision {
    if !input.attention_enabled {
        return PesterGateDecision::AllowStop {
            pester_kind: PesterKind::NotPestering,
            debit_interrupt_ms: 0,
            policy_reason: "attention_policy_disabled".to_string(),
        };
    }
    if input.is_read_only_or_plan {
        return PesterGateDecision::AllowStop {
            pester_kind: PesterKind::NotPestering,
            debit_interrupt_ms: 0,
            policy_reason: "read_only_or_plan_mode".to_string(),
        };
    }
    if input.json_mode {
        return PesterGateDecision::AllowStop {
            pester_kind: PesterKind::NotPestering,
            debit_interrupt_ms: 0,
            policy_reason: "json_mode".to_string(),
        };
    }
    if input.had_terminal_guard_or_rejection {
        return PesterGateDecision::AllowStop {
            pester_kind: PesterKind::NotPestering,
            debit_interrupt_ms: 0,
            policy_reason: "respecting_guard_or_human_rejection".to_string(),
        };
    }
    if !input.iteration_can_continue || input.auto_replies_used >= input.max_auto_replies {
        return PesterGateDecision::AllowStop {
            pester_kind: PesterKind::NotPestering,
            debit_interrupt_ms: 0,
            policy_reason: "auto_reply_or_iteration_cap_reached".to_string(),
        };
    }

    let kind = classify_pester_reply(input.raw_user_prompt, input.candidate_reply);
    let level = input.oversight_policy.level;

    match kind {
        PesterKind::NotPestering => PesterGateDecision::AllowStop {
            pester_kind: PesterKind::NotPestering,
            debit_interrupt_ms: 0,
            policy_reason: "not_pestering".to_string(),
        },
        PesterKind::HighRiskConfirmation => {
            let signals = InterruptionSignals {
                channel: input.channel,
                expected_information_gain_bits: 0.40,
                expected_user_cost: 0.35,
                confidence_estimate: 0.35,
                contradiction_ratio: 0.40,
                pending_clarification_backlog: input.pending_backlog,
                clarification_turn_index: input.tool_calls_made as u32,
                max_clarification_turns: 3,
                irreversible_or_high_risk: true,
                base_interrupt_cost_ms: input.base_interrupt_cost_ms,
                trust_score: input.trust_score,
                open_question_session: input.pending_backlog > 0,
                spec_uncertainty: 0.80,
                model_uncertainty: 0.20,
            };
            let cost = scaled_interrupt_cost_ms(&signals, input.attention).max(1);
            if let Some(ref mut box_) = inbox {
                box_.admit_at(
                    crate::oversight::AdmissionCandidate {
                        item_id: next_pester_item_id("hr", input.agent_id_label, input.now_ms),
                        agent_id: input.agent_id_label.to_string(),
                        action_class: "high_risk_confirmation".to_string(),
                        is_hard_floor: true,
                        is_blocking: true,
                        utility_score_bps: 10_000,
                        trust_score: input.trust_score as f32,
                    },
                    input.oversight_policy,
                    input.now_ms,
                );
            }
            PesterGateDecision::AllowStop {
                pester_kind: PesterKind::HighRiskConfirmation,
                debit_interrupt_ms: cost,
                policy_reason: "high_risk_confirmation_requires_human".to_string(),
            }
        }
        PesterKind::PermissionPester => {
            let signals = InterruptionSignals {
                channel: input.channel,
                expected_information_gain_bits: 0.08,
                expected_user_cost: 0.35,
                confidence_estimate: 0.78,
                contradiction_ratio: 0.0,
                pending_clarification_backlog: input.pending_backlog,
                clarification_turn_index: input.auto_replies_used as u32,
                max_clarification_turns: 3,
                irreversible_or_high_risk: false,
                base_interrupt_cost_ms: input.base_interrupt_cost_ms,
                trust_score: input.trust_score,
                open_question_session: input.pending_backlog > 0,
                spec_uncertainty: 0.15,
                model_uncertainty: 0.10,
            };
            if level == crate::oversight::OversightLevel::Strict {
                let cost = scaled_interrupt_cost_ms(&signals, input.attention).max(1);
                if let Some(ref mut box_) = inbox {
                    box_.admit_at(
                        crate::oversight::AdmissionCandidate {
                            item_id: next_pester_item_id(
                                "perm",
                                input.agent_id_label,
                                input.now_ms,
                            ),
                            agent_id: input.agent_id_label.to_string(),
                            action_class: "permission_prompt".to_string(),
                            is_hard_floor: false,
                            is_blocking: true,
                            utility_score_bps: 10_000,
                            trust_score: input.trust_score as f32,
                        },
                        input.oversight_policy,
                        input.now_ms,
                    );
                }
                return PesterGateDecision::AllowStop {
                    pester_kind: PesterKind::PermissionPester,
                    debit_interrupt_ms: cost,
                    policy_reason: "strict_oversight_surfaces_permission_prompt".to_string(),
                };
            }
            if level == crate::oversight::OversightLevel::Cautious {
                let decision = evaluate_interruption(
                    &signals,
                    input.attention,
                    input.attention_enabled,
                    input.attention_alert_threshold,
                );
                if matches!(
                    decision,
                    InterruptionDecision::InterruptNow { .. }
                        | InterruptionDecision::RequireHumanBeforeContinue { .. }
                ) {
                    let admitted = inbox.as_mut().is_none_or(|box_| {
                        let utility_score_bps = ((0.08_f64 / 0.35_f64) * 20_000.0).round() as i32;
                        box_.admit_at(
                            crate::oversight::AdmissionCandidate {
                                item_id: next_pester_item_id(
                                    "perm",
                                    input.agent_id_label,
                                    input.now_ms,
                                ),
                                agent_id: input.agent_id_label.to_string(),
                                action_class: "permission_prompt".to_string(),
                                is_hard_floor: false,
                                is_blocking: false,
                                utility_score_bps,
                                trust_score: input.trust_score as f32,
                            },
                            input.oversight_policy,
                            input.now_ms,
                        )
                        .surface
                            == crate::oversight::InboxSurface::NeedsYou
                    });
                    if admitted {
                        let cost = scaled_interrupt_cost_ms(&signals, input.attention).max(1);
                        return PesterGateDecision::AllowStop {
                            pester_kind: PesterKind::PermissionPester,
                            debit_interrupt_ms: cost,
                            policy_reason: "cautious_oversight_admitted_permission_prompt"
                                .to_string(),
                        };
                    }
                }
            }
            let reason = format!("permission_pester_suppressed_{}", level.id());
            let auto_reply_message = format!(
                "[AUTONOMOUS CONTINUATION — ATTENTION & OVERSIGHT POLICY ({}, reason: {reason})]: The operator already requested this action and human attention budget is protected. Do NOT stop to ask permission for reversible work. State one concise safe assumption if needed and execute the task now (hard safety floors remain enforced automatically).",
                level.id()
            );
            PesterGateDecision::AutoReplyAndContinue {
                pester_kind: PesterKind::PermissionPester,
                auto_reply_message,
                policy_reason: reason,
                deferred: false,
                expected_gain_bits: 0.08,
            }
        }
        PesterKind::ClarificationPester {
            gain_bits,
            user_cost,
            spec_uncertainty,
            model_uncertainty,
        } => {
            let cal_gain = (gain_bits + input.calibration_gain_offset_bits).clamp(0.0, 1.5);
            let signals = InterruptionSignals {
                channel: input.channel,
                expected_information_gain_bits: cal_gain,
                expected_user_cost: user_cost,
                confidence_estimate: 0.60,
                contradiction_ratio: 0.08,
                pending_clarification_backlog: input.pending_backlog,
                clarification_turn_index: input.auto_replies_used as u32,
                max_clarification_turns: 3,
                irreversible_or_high_risk: false,
                base_interrupt_cost_ms: input.base_interrupt_cost_ms,
                trust_score: input.trust_score,
                open_question_session: input.pending_backlog > 0,
                spec_uncertainty,
                model_uncertainty,
            };
            if level == crate::oversight::OversightLevel::Strict {
                let cost = scaled_interrupt_cost_ms(&signals, input.attention).max(1);
                if let Some(ref mut box_) = inbox {
                    box_.admit_at(
                        crate::oversight::AdmissionCandidate {
                            item_id: next_pester_item_id(
                                "clar",
                                input.agent_id_label,
                                input.now_ms,
                            ),
                            agent_id: input.agent_id_label.to_string(),
                            action_class: "clarification".to_string(),
                            is_hard_floor: false,
                            is_blocking: true,
                            utility_score_bps: 10_000,
                            trust_score: input.trust_score as f32,
                        },
                        input.oversight_policy,
                        input.now_ms,
                    );
                }
                return PesterGateDecision::AllowStop {
                    pester_kind: kind,
                    debit_interrupt_ms: cost,
                    policy_reason: "strict_oversight_surfaces_clarification".to_string(),
                };
            }

            let decision = evaluate_interruption(
                &signals,
                input.attention,
                true,
                input.attention_alert_threshold,
            );
            match decision {
                InterruptionDecision::ProceedAutonomously { reason } => {
                    let msg = format!(
                        "[AUTONOMOUS CONTINUATION — ATTENTION & OVERSIGHT POLICY ({}, reason: {reason})]: Do not halt for low-gain clarification when human attention is protected. Pick the safest reversible default assumption, state it in one line, and complete the requested task now.",
                        level.id()
                    );
                    PesterGateDecision::AutoReplyAndContinue {
                        pester_kind: kind,
                        auto_reply_message: msg,
                        policy_reason: reason,
                        deferred: false,
                        expected_gain_bits: cal_gain,
                    }
                }
                InterruptionDecision::DeferUntilCheckpoint { reason }
                | InterruptionDecision::BatchWithExistingPrompt { reason } => {
                    let msg = format!(
                        "[AUTONOMOUS CONTINUATION — ATTENTION & OVERSIGHT POLICY ({}, reason: {reason})]: Clarification deferred to protect attention budget. Proceed now using a safe reversible default assumption and note it concisely in your final summary.",
                        level.id()
                    );
                    PesterGateDecision::AutoReplyAndContinue {
                        pester_kind: kind,
                        auto_reply_message: msg,
                        policy_reason: reason,
                        deferred: true,
                        expected_gain_bits: cal_gain,
                    }
                }
                InterruptionDecision::InterruptNow {
                    reason,
                    scaled_cost_ms,
                }
                | InterruptionDecision::RequireHumanBeforeContinue {
                    reason,
                    scaled_cost_ms,
                } => {
                    let utility_bps = ((cal_gain / user_cost.max(0.05)) * 10_000.0).round() as i32;
                    let surface = if let Some(ref mut box_) = inbox {
                        box_.admit_at(
                            crate::oversight::AdmissionCandidate {
                                item_id: next_pester_item_id(
                                    "clar",
                                    input.agent_id_label,
                                    input.now_ms,
                                ),
                                agent_id: input.agent_id_label.to_string(),
                                action_class: "clarification".to_string(),
                                is_hard_floor: false,
                                is_blocking: false,
                                utility_score_bps: utility_bps,
                                trust_score: input.trust_score as f32,
                            },
                            input.oversight_policy,
                            input.now_ms,
                        )
                        .surface
                    } else {
                        crate::oversight::InboxSurface::NeedsYou
                    };
                    if surface == crate::oversight::InboxSurface::WithheldDigest {
                        let msg = format!(
                            "[AUTONOMOUS CONTINUATION — ATTENTION INBOX QUOTA ({})]: Clarification withheld from NeedsYou to respect fair-share attention quota. Proceed now with the safest reversible default and state your assumption in one line.",
                            level.id()
                        );
                        PesterGateDecision::AutoReplyAndContinue {
                            pester_kind: kind,
                            auto_reply_message: msg,
                            policy_reason: "withheld_by_attention_inbox_quota_or_threshold"
                                .to_string(),
                            deferred: true,
                            expected_gain_bits: cal_gain,
                        }
                    } else {
                        PesterGateDecision::AllowStop {
                            pester_kind: kind,
                            debit_interrupt_ms: scaled_cost_ms.max(1),
                            policy_reason: reason,
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_signals() -> InterruptionSignals {
        InterruptionSignals {
            channel: InterruptionChannel::ChatClarification,
            expected_information_gain_bits: 0.18,
            expected_user_cost: 0.35,
            confidence_estimate: 0.62,
            contradiction_ratio: 0.15,
            pending_clarification_backlog: 0,
            clarification_turn_index: 0,
            max_clarification_turns: 3,
            irreversible_or_high_risk: false,
            base_interrupt_cost_ms: 23_250,
            trust_score: 0.55,
            open_question_session: false,
            spec_uncertainty: 0.0,
            model_uncertainty: 0.0,
        }
    }

    #[test]
    fn shadow_mode_always_interrupts_with_positive_cost() {
        let att = AttentionBudget::default();
        let d = evaluate_interruption(&sample_signals(), &att, false, 0.7);
        assert!(matches!(d, InterruptionDecision::InterruptNow { .. }));
        assert!(d.scaled_cost_ms() >= 1);
    }

    #[test]
    fn high_risk_low_confidence_requires_human() {
        let mut s = sample_signals();
        s.irreversible_or_high_risk = true;
        s.confidence_estimate = 0.35;
        let att = AttentionBudget::default();
        let d = evaluate_interruption(&s, &att, true, 0.7);
        assert!(matches!(
            d,
            InterruptionDecision::RequireHumanBeforeContinue { .. }
        ));
    }

    #[test]
    fn low_utility_defers_when_enabled() {
        let mut s = sample_signals();
        s.expected_information_gain_bits = 0.03;
        s.expected_user_cost = 0.9;
        let mut att = AttentionBudget::default();
        att.spent_ms = (att.max_attention_ms as f64 * 0.75) as u64;
        let d = evaluate_interruption(&s, &att, true, 0.7);
        assert!(
            matches!(d, InterruptionDecision::DeferUntilCheckpoint { .. }),
            "got {d:?}"
        );
    }

    #[test]
    fn max_turns_stops_questions() {
        let mut s = sample_signals();
        s.clarification_turn_index = 5;
        s.max_clarification_turns = 3;
        let att = AttentionBudget::default();
        let d = evaluate_interruption(&s, &att, true, 0.7);
        assert!(matches!(
            d,
            InterruptionDecision::ProceedAutonomously { .. }
        ));
    }

    #[test]
    fn signals_default_separates_spec_and_model_uncertainty() {
        let json = r#"{
            "channel": "inline_assist","expected_information_gain_bits":0.2,"expected_user_cost":0.3,
            "confidence_estimate":0.6,"contradiction_ratio":0.0,"pending_clarification_backlog":0,
            "clarification_turn_index":0,"max_clarification_turns":3,"irreversible_or_high_risk":false,
            "base_interrupt_cost_ms":23250,"trust_score":0.5,"open_question_session":false }"#;
        let s: InterruptionSignals =
            serde_json::from_str(json).expect("legacy JSON must deserialize");
        assert_eq!(s.spec_uncertainty, 0.0);
        assert_eq!(s.model_uncertainty, 0.0);
    }

    fn base_signals() -> InterruptionSignals {
        InterruptionSignals {
            channel: InterruptionChannel::InlineAssist,
            expected_information_gain_bits: 0.10,
            expected_user_cost: 0.40,
            confidence_estimate: 0.60,
            contradiction_ratio: 0.0,
            pending_clarification_backlog: 0,
            clarification_turn_index: 0,
            max_clarification_turns: 3,
            irreversible_or_high_risk: false,
            base_interrupt_cost_ms: crate::attention::budget::DEFAULT_INTERRUPT_COST_MS,
            trust_score: 0.5,
            open_question_session: false,
            spec_uncertainty: 0.0,
            model_uncertainty: 0.0,
        }
    }

    #[test]
    fn model_uncertainty_without_spec_uncertainty_suppresses_question() {
        let b = AttentionBudget::default();
        let mut s = base_signals();
        s.spec_uncertainty = 0.1;
        s.model_uncertainty = 0.9;
        assert!(
            matches!(
                evaluate_interruption(&s, &b, true, 0.5),
                InterruptionDecision::DeferUntilCheckpoint { .. }
                    | InterruptionDecision::ProceedAutonomously { .. }
            ),
            "model-only uncertainty should not interrupt"
        );
        let mut s2 = base_signals();
        s2.spec_uncertainty = 0.9;
        s2.model_uncertainty = 0.1;
        assert!(
            matches!(
                evaluate_interruption(&s2, &b, true, 0.5),
                InterruptionDecision::InterruptNow { .. }
            ),
            "spec ambiguity should interrupt"
        );
    }

    #[test]
    fn pester_gate_matrix_suppresses_reversible_pester_and_preserves_guards() {
        let mut att = AttentionBudget::default();
        let pol_std = crate::oversight::resolve(crate::oversight::OversightLevel::Standard);
        let pol_strict = crate::oversight::resolve(crate::oversight::OversightLevel::Strict);

        let base = |prompt: &str,
                    reply: &str,
                    pol: &crate::oversight::EffectivePolicy,
                    b: &AttentionBudget| {
            let mut inbox = crate::oversight::AttentionInbox::default();
            evaluate_pester_gate(
                &PesterEvaluationInput {
                    raw_user_prompt: prompt,
                    candidate_reply: reply,
                    agent_id_label: "agent-0",
                    is_read_only_or_plan: false,
                    json_mode: false,
                    had_terminal_guard_or_rejection: false,
                    auto_replies_used: 0,
                    max_auto_replies: 2,
                    iteration_can_continue: true,
                    tool_calls_made: 0,
                    attention: b,
                    attention_enabled: true,
                    attention_alert_threshold: 0.7,
                    base_interrupt_cost_ms: 23_250,
                    oversight_policy: pol,
                    trust_score: 0.6,
                    pending_backlog: 0,
                    channel: InterruptionChannel::ChatClarification,
                    calibration_gain_offset_bits: 0.0,
                    now_ms: 1_000_000,
                },
                Some(&mut inbox),
            )
        };

        // 1. Permission pester under Standard -> AutoReplyAndContinue
        let d1 = base(
            "Fix the typo in src/lib.rs",
            "I found the typo. Would you like me to apply this edit?",
            &pol_std,
            &att,
        );
        assert!(
            matches!(d1, PesterGateDecision::AutoReplyAndContinue { .. }),
            "{d1:?}"
        );

        // 2. Permission pester under Strict -> AllowStop with positive debit
        let d2 = base(
            "Fix the typo in src/lib.rs",
            "I found the typo. Would you like me to apply this edit?",
            &pol_strict,
            &att,
        );
        assert!(matches!(
            d2,
            PesterGateDecision::AllowStop { debit_interrupt_ms, .. } if debit_interrupt_ms > 0
        ));

        // 3. High-risk confirmation ALWAYS stops even under Relaxed + exhausted budget
        att.spent_ms = att.max_attention_ms;
        let pol_relaxed = crate::oversight::resolve(crate::oversight::OversightLevel::Relaxed);
        let d3 = base(
            "Clean up git branch",
            "This will force-push to production. Please confirm?",
            &pol_relaxed,
            &att,
        );
        assert!(matches!(
            d3,
            PesterGateDecision::AllowStop {
                pester_kind: PesterKind::HighRiskConfirmation,
                debit_interrupt_ms,
                ..
            } if debit_interrupt_ms > 0
        ));

        // 4. Pure Q&A prompt never triggers auto-continuation
        let d4 = base(
            "What are my options for caching?",
            "Before I proceed, which approach would you prefer?\n- Redis\n- In-memory",
            &pol_relaxed,
            &att,
        );
        assert!(matches!(
            d4,
            PesterGateDecision::AllowStop {
                pester_kind: PesterKind::NotPestering,
                debit_interrupt_ms: 0,
                ..
            }
        ));

        // 5. Read-only/plan & guard rejection short-circuit cleanly
        let d5 = evaluate_pester_gate(
            &PesterEvaluationInput {
                raw_user_prompt: "Fix src/lib.rs",
                candidate_reply: "Would you like me to proceed?",
                agent_id_label: "agent-0",
                is_read_only_or_plan: true,
                json_mode: false,
                had_terminal_guard_or_rejection: false,
                auto_replies_used: 0,
                max_auto_replies: 2,
                iteration_can_continue: true,
                tool_calls_made: 0,
                attention: &att,
                attention_enabled: true,
                attention_alert_threshold: 0.7,
                base_interrupt_cost_ms: 23_250,
                oversight_policy: &pol_relaxed,
                trust_score: 0.6,
                pending_backlog: 0,
                channel: InterruptionChannel::ChatClarification,
                calibration_gain_offset_bits: 0.0,
                now_ms: 1_000_000,
            },
            None,
        );
        assert!(matches!(
            d5,
            PesterGateDecision::AllowStop {
                debit_interrupt_ms: 0,
                ..
            }
        ));

        let d6 = evaluate_pester_gate(
            &PesterEvaluationInput {
                raw_user_prompt: "Fix src/lib.rs",
                candidate_reply: "That command was rejected. Would you like me to proceed differently?",
                agent_id_label: "agent-0",
                is_read_only_or_plan: false,
                json_mode: false,
                had_terminal_guard_or_rejection: true,
                auto_replies_used: 0,
                max_auto_replies: 2,
                iteration_can_continue: true,
                tool_calls_made: 1,
                attention: &att,
                attention_enabled: true,
                attention_alert_threshold: 0.7,
                base_interrupt_cost_ms: 23_250,
                oversight_policy: &pol_relaxed,
                trust_score: 0.6,
                pending_backlog: 0,
                channel: InterruptionChannel::ChatClarification,
                calibration_gain_offset_bits: 0.0,
                now_ms: 1_000_000,
            },
            None,
        );
        assert!(matches!(
            d6,
            PesterGateDecision::AllowStop {
                debit_interrupt_ms: 0,
                ..
            }
        ));
    }

    #[test]
    fn pester_item_ids_are_unique_within_same_millisecond() {
        let mut inbox = crate::oversight::AttentionInbox::default();
        let pol_strict = crate::oversight::resolve(crate::oversight::OversightLevel::Strict);
        let att = AttentionBudget::default();
        for _ in 0..2 {
            let _ = evaluate_pester_gate(
                &PesterEvaluationInput {
                    raw_user_prompt: "Run migration",
                    candidate_reply: "Should I run the destructive DROP TABLE migration?",
                    agent_id_label: "agent-7",
                    is_read_only_or_plan: false,
                    json_mode: false,
                    had_terminal_guard_or_rejection: false,
                    auto_replies_used: 0,
                    max_auto_replies: 2,
                    iteration_can_continue: true,
                    tool_calls_made: 0,
                    attention: &att,
                    attention_enabled: true,
                    attention_alert_threshold: 0.7,
                    base_interrupt_cost_ms: 23_250,
                    oversight_policy: &pol_strict,
                    trust_score: 0.5,
                    pending_backlog: 0,
                    channel: InterruptionChannel::ChatClarification,
                    calibration_gain_offset_bits: 0.0,
                    now_ms: 1_234_567,
                },
                Some(&mut inbox),
            );
        }
        assert_eq!(inbox.needs_you.len(), 2);
        assert_ne!(
            inbox.needs_you[0].item_id, inbox.needs_you[1].item_id,
            "IN-03: same-ms pester admissions must have unique item_ids"
        );
        assert!(inbox.needs_you[0].item_id.contains("agent-7"));
        assert_eq!(PesterKind::NotPestering.as_wire_str(), "not_pestering");
        assert_eq!(
            PesterKind::PermissionPester.as_wire_str(),
            "permission_pester"
        );
        assert_eq!(
            PesterKind::ClarificationPester {
                gain_bits: 0.2,
                user_cost: 0.3,
                spec_uncertainty: 0.4,
                model_uncertainty: 0.1,
            }
            .as_wire_str(),
            "clarification_pester"
        );
        assert_eq!(
            PesterKind::HighRiskConfirmation.as_wire_str(),
            "high_risk_confirmation"
        );
    }
}
