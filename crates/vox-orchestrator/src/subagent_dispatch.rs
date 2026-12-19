//! Sub-agent dispatch router: spawn vs. inline decision (D4).
//!
//! Decides whether to spawn a child sub-agent, run inline, or reject a dispatch
//! request based on task complexity, agent chain depth, and budget state.
//! All logic is pure: no async, no I/O.

use serde::{Deserialize, Serialize};

/// Decision made by the dispatch router.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DispatchDecision {
    /// Spawn a new child agent for this subtask.
    Spawn,
    /// Execute the subtask inline in the current agent context.
    Inline,
    /// Reject: chain depth exceeded the safety limit.
    Reject,
}

impl std::fmt::Display for DispatchDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn => write!(f, "spawn"),
            Self::Inline => write!(f, "inline"),
            Self::Reject => write!(f, "reject"),
        }
    }
}

/// Signals consumed by the dispatch router.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchSignal {
    /// Task complexity 0–10.
    pub complexity: u8,
    /// Current spawn-chain depth (0 = root agent).
    pub chain_depth: u32,
    /// True when session budget is exhausted — avoids spawning expensive child.
    pub budget_exhausted: bool,
    /// True when the parent agent holds a file lock that would be inherited.
    pub parent_lock_held: bool,
    /// Currently active concurrent leaf workers.
    #[serde(default)]
    pub active_workers: usize,
    /// Target file paths for the candidate task.
    #[serde(default)]
    pub target_files: Vec<String>,
}

impl Default for DispatchSignal {
    fn default() -> Self {
        Self {
            complexity: 5,
            chain_depth: 0,
            budget_exhausted: false,
            parent_lock_held: false,
            active_workers: 0,
            target_files: Vec::new(),
        }
    }
}

fn default_max_concurrent_workers() -> usize {
    7
}

/// Thresholds loaded from contract YAML. Defaults mirror contract defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchConfig {
    /// Complexity ≥ this → prefer Spawn (if not overridden).
    pub spawn_complexity_threshold: u8,
    /// Chain depth ≥ this → Reject (hard safety limit).
    pub max_chain_depth: u32,
    /// Active concurrent worker count ≥ this → Inline.
    #[serde(default = "default_max_concurrent_workers")]
    pub max_concurrent_workers: usize,
}

impl Default for DispatchConfig {
    fn default() -> Self {
        Self {
            spawn_complexity_threshold: 6,
            max_chain_depth: 1,
            max_concurrent_workers: default_max_concurrent_workers(),
        }
    }
}

/// Pure dispatch router.
pub struct DispatchRouter {
    config: DispatchConfig,
}

impl DispatchRouter {
    pub fn new(config: DispatchConfig) -> Self {
        Self { config }
    }

    /// Route a dispatch request to Spawn, Inline, or Reject.
    ///
    /// Resolution order:
    /// 1. `chain_depth >= max_chain_depth` → Reject.
    /// 2. `budget_exhausted || parent_lock_held` → Inline.
    /// 3. All targets resolve to one distinct file (any extension) → Inline (tightly coupled same-file edits stay single-agent).
    /// 4. `active_workers >= max_concurrent_workers` → Inline.
    /// 5. `complexity >= spawn_complexity_threshold` → Spawn, else Inline.
    #[must_use]
    #[inline]
    pub fn route(&self, signal: &DispatchSignal) -> DispatchDecision {
        if signal.chain_depth >= self.config.max_chain_depth {
            return DispatchDecision::Reject;
        }
        if signal.budget_exhausted || signal.parent_lock_held {
            return DispatchDecision::Inline;
        }
        let mut distinct = signal.target_files.iter().map(|p| p.replace('\\', "/"));
        if let Some(first) = distinct.next()
            && distinct.all(|p| p == first)
        {
            return DispatchDecision::Inline;
        }
        if signal.active_workers >= self.config.max_concurrent_workers {
            return DispatchDecision::Inline;
        }
        if signal.complexity >= self.config.spawn_complexity_threshold {
            DispatchDecision::Spawn
        } else {
            DispatchDecision::Inline
        }
    }

    /// Like [`Self::route`], plus emits [`vox_telemetry::TelemetryEvent::AiFixture`] subagent telemetry.
    #[must_use]
    pub fn route_with_telemetry(
        &self,
        signal: &DispatchSignal,
        session_id: Option<String>,
    ) -> DispatchDecision {
        let decision = self.route(signal);
        let trace_ctx = vox_telemetry::current_trace_ctx();
        let payload = vox_telemetry::SubagentDispatchTelemetryPayload {
            metric_type: vox_telemetry::METRIC_TYPE_SUBAGENT_DISPATCH.to_string(),
            decision: decision.to_string(),
            complexity: Some(u32::from(signal.complexity)),
            chain_depth: Some(signal.chain_depth),
            session_id,
            parent_task_id: trace_ctx.parent_task_id,
            span_depth: Some(u32::from(trace_ctx.span_depth)),
            dispatch_latency_ms: None,
        };
        vox_telemetry::record_event!(&vox_telemetry::TelemetryEvent::AiFixture(
            vox_telemetry::AiFixtureEvent::SubagentDispatch(payload)
        ));
        decision
    }
}

/// Metric payload emitted when a sub-agent is dispatched.
/// Serialize-only — see `TripEvent` for rationale on the missing `Deserialize`.
#[derive(Debug, Clone, Serialize)]
pub struct SubAgentDispatchEvent {
    pub metric_type: &'static str,
    pub decision: String,
    pub complexity: u8,
    pub chain_depth: u32,
    pub session_id: Option<String>,
    /// Phase C: parent task id from the ambient TraceContext.
    pub parent_task_id: Option<u64>,
    /// Phase C: span depth from the ambient TraceContext.
    pub span_depth: u16,
    /// Phase C: wall time from dispatch start to decision emit (ms).
    pub dispatch_latency_ms: Option<u64>,
}

impl SubAgentDispatchEvent {
    pub fn new(
        decision: DispatchDecision,
        signal: &DispatchSignal,
        session_id: Option<String>,
    ) -> Self {
        let trace_ctx = vox_telemetry::current_trace_ctx();
        Self {
            metric_type: vox_db::research_metrics_contract::METRIC_TYPE_SUBAGENT_DISPATCH,
            decision: decision.to_string(),
            complexity: signal.complexity,
            chain_depth: signal.chain_depth,
            session_id,
            parent_task_id: trace_ctx.parent_task_id,
            span_depth: trace_ctx.span_depth,
            dispatch_latency_ms: None, // populated by callers that measure dispatch latency
        }
    }
}

/// Metric payload emitted when chain depth hits the safety limit.
/// Serialize-only — see `TripEvent` for rationale on the missing `Deserialize`.
#[derive(Debug, Clone, Serialize)]
pub struct ChainDepthAlertEvent {
    pub metric_type: &'static str,
    pub current_depth: u32,
    pub max_depth: u32,
    pub session_id: Option<String>,
}

impl ChainDepthAlertEvent {
    pub fn new(current_depth: u32, max_depth: u32, session_id: Option<String>) -> Self {
        Self {
            metric_type: vox_db::research_metrics_contract::METRIC_TYPE_CHAIN_DEPTH_ALERT,
            current_depth,
            max_depth,
            session_id,
        }
    }
}

/// Execution privilege boundary separating orchestrating lead hubs from leaf workers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionPrivilegeMode {
    /// Coordinator/lead hub: delegates and synthesizes; cannot directly mutate files.
    KernelLeadHub,
    /// Leaf worker: edits files and verifies; cannot recursively spawn subagents.
    UserLeafWorker,
}

const KERNEL_LEAD_HUB_STRIPPED_TOOLS: &[&str] = &[
    "Edit",
    "Write",
    "edit_file",
    "write_file",
    "vox_write_file",
    "vox_edit_file",
    "vox_patch_file",
    "vox_apply_structured_edit",
    "vox_generate_code",
    "vox_revert_file",
    "vox_terminal_exec",
];

const USER_LEAF_WORKER_STRIPPED_TOOLS: &[&str] = &[
    "Task",
    "invoke_subagent",
    "vox_spawn_agent",
    "vox_delegate_task",
    "vox_agy_delegate",
    "vox_agy_delegate_batch",
    "vox_submit_task",
];

impl ExecutionPrivilegeMode {
    /// Lead-hub mode applies to read-only `plan` turns: the orchestrator plans and delegates, Edit/Write are removed.
    #[must_use]
    pub fn for_permission_wire(permission_mode: Option<&str>) -> Option<Self> {
        (permission_mode.map(str::trim) == Some("plan")).then_some(Self::KernelLeadHub)
    }

    /// True when `tool` is physically removed for this mode.
    #[must_use]
    pub fn strips(self, tool: &str) -> bool {
        match self {
            Self::KernelLeadHub => KERNEL_LEAD_HUB_STRIPPED_TOOLS,
            Self::UserLeafWorker => USER_LEAF_WORKER_STRIPPED_TOOLS,
        }
        .contains(&tool)
    }
}

/// Filter a tool allowlist according to the active [`ExecutionPrivilegeMode`].
#[must_use]
pub fn filter_tools_for_privilege_mode<'a>(
    mode: ExecutionPrivilegeMode,
    tool_names: &[&'a str],
) -> Vec<&'a str> {
    let denied = match mode {
        ExecutionPrivilegeMode::KernelLeadHub => KERNEL_LEAD_HUB_STRIPPED_TOOLS,
        ExecutionPrivilegeMode::UserLeafWorker => USER_LEAF_WORKER_STRIPPED_TOOLS,
    };
    tool_names
        .iter()
        .copied()
        .filter(|name| !denied.contains(name))
        .collect()
}

/// Enforce the 150-line budget on prompts dispatched to leaf workers.
pub fn validate_leaf_worker_prompt_lines(prompt: &str) -> Result<(), String> {
    let line_count = prompt.lines().count();
    if line_count > 150 {
        Err(format!(
            "leaf worker prompt exceeds 150-line limit ({line_count} lines)"
        ))
    } else {
        Ok(())
    }
}

/// Typed structured completion receipt emitted by a leaf worker instead of raw transcript dumps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeafWorkerReceiptV1 {
    pub schema_version: String,
    pub status: String,
    pub touched_files: Vec<String>,
    pub verification_passed: bool,
    pub artifact_pointer: Option<String>,
    pub summary: String,
}

impl LeafWorkerReceiptV1 {
    /// Parse a leaf worker's completion summary (JSON, optionally fenced) and validate it.
    pub fn parse(summary: &str) -> Result<Self, String> {
        let text = summary.trim();
        let text = text
            .strip_prefix("```json")
            .map_or(text, |t| t.trim_end_matches("```").trim());
        let receipt: Self =
            serde_json::from_str(text).map_err(|e| format!("invalid LeafWorkerReceiptV1: {e}"))?;
        receipt.validate()?;
        Ok(receipt)
    }

    /// Validate receipt invariants: non-empty `schema_version`, `summary.len() <= 2000`,
    /// and no raw transcript lines (`"user:"` / `"assistant:"` prefixes).
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version.trim().is_empty() {
            return Err("schema_version must not be empty".to_string());
        }
        if self.summary.len() > 2000 {
            return Err(format!(
                "summary exceeds 2000 bytes ({} bytes)",
                self.summary.len()
            ));
        }
        for line in self.summary.lines() {
            let trimmed = line.trim_start().to_ascii_lowercase();
            if trimmed.starts_with("user:") || trimmed.starts_with("assistant:") {
                return Err(
                    "summary must not contain raw transcript lines (`user:` or `assistant:`)"
                        .to_string(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn router() -> DispatchRouter {
        DispatchRouter::new(DispatchConfig::default())
    }

    #[test]
    fn low_complexity_uses_inline() {
        let r = router();
        let sig = DispatchSignal {
            complexity: 3,
            ..Default::default()
        };
        assert_eq!(r.route(&sig), DispatchDecision::Inline);
    }

    #[test]
    fn high_complexity_spawns() {
        let r = router();
        let sig = DispatchSignal {
            complexity: 8,
            ..Default::default()
        };
        assert_eq!(r.route(&sig), DispatchDecision::Spawn);
    }

    #[test]
    fn at_spawn_complexity_threshold_spawns() {
        let r = router();
        let sig = DispatchSignal {
            complexity: 6,
            ..Default::default()
        };
        assert_eq!(r.route(&sig), DispatchDecision::Spawn);
    }

    #[test]
    fn root_depth_zero_can_spawn_and_depth_one_rejects() {
        let r = router();
        let root_sig = DispatchSignal {
            complexity: 8,
            chain_depth: 0,
            ..Default::default()
        };
        assert_eq!(r.route(&root_sig), DispatchDecision::Spawn);

        let child_sig = DispatchSignal {
            complexity: 8,
            chain_depth: 1,
            ..Default::default()
        };
        assert_eq!(r.route(&child_sig), DispatchDecision::Reject);
    }

    #[test]
    fn chain_depth_above_limit_rejects() {
        let r = router();
        let sig = DispatchSignal {
            complexity: 8,
            chain_depth: 10,
            ..Default::default()
        };
        assert_eq!(r.route(&sig), DispatchDecision::Reject);
    }

    #[test]
    fn budget_exhausted_forces_inline() {
        let r = router();
        let sig = DispatchSignal {
            complexity: 9,
            budget_exhausted: true,
            ..Default::default()
        };
        assert_eq!(r.route(&sig), DispatchDecision::Inline);
    }

    #[test]
    fn parent_lock_forces_inline() {
        let r = router();
        let sig = DispatchSignal {
            complexity: 9,
            parent_lock_held: true,
            ..Default::default()
        };
        assert_eq!(r.route(&sig), DispatchDecision::Inline);
    }

    #[test]
    fn single_vox_file_forces_inline() {
        let r = router();
        let single_vox = DispatchSignal {
            complexity: 9,
            target_files: vec!["src/main.vox".to_string()],
            ..Default::default()
        };
        assert_eq!(r.route(&single_vox), DispatchDecision::Inline);

        let multi_vox = DispatchSignal {
            complexity: 9,
            target_files: vec!["src/a.vox".to_string(), "src/b.vox".to_string()],
            ..Default::default()
        };
        assert_eq!(r.route(&multi_vox), DispatchDecision::Spawn);

        let single_rs = DispatchSignal {
            complexity: 9,
            target_files: vec!["src/lib.rs".to_string()],
            ..Default::default()
        };
        // Any single file stays single-agent, including one file named by several tasks.
        assert_eq!(r.route(&single_rs), DispatchDecision::Inline);
        let same_file_many_tasks = DispatchSignal {
            complexity: 9,
            target_files: vec!["src/lib.rs".to_string(), "src\\lib.rs".to_string()],
            ..Default::default()
        };
        assert_eq!(r.route(&same_file_many_tasks), DispatchDecision::Inline);
        let two_files = DispatchSignal {
            complexity: 9,
            target_files: vec!["src/lib.rs".to_string(), "src/main.rs".to_string()],
            ..Default::default()
        };
        assert_eq!(r.route(&two_files), DispatchDecision::Spawn);
    }

    #[test]
    fn worker_cap_at_seven_forces_inline() {
        let r = router();
        let below_cap = DispatchSignal {
            complexity: 9,
            active_workers: 6,
            ..Default::default()
        };
        assert_eq!(r.route(&below_cap), DispatchDecision::Spawn);

        let at_cap = DispatchSignal {
            complexity: 9,
            active_workers: 7,
            ..Default::default()
        };
        assert_eq!(r.route(&at_cap), DispatchDecision::Inline);
    }

    #[test]
    fn reject_takes_priority_over_inline_constraints() {
        let r = router();
        let sig = DispatchSignal {
            complexity: 9,
            chain_depth: 1,
            budget_exhausted: true,
            parent_lock_held: true,
            active_workers: 7,
            target_files: vec!["only.vox".to_string()],
        };
        assert_eq!(r.route(&sig), DispatchDecision::Reject);
    }

    #[test]
    fn privilege_mode_tool_filtering_enforces_boundaries() {
        let all_tools = [
            "read_file",
            "Edit",
            "Write",
            "edit_file",
            "write_file",
            "vox_write_file",
            "vox_edit_file",
            "vox_patch_file",
            "vox_apply_structured_edit",
            "Task",
            "invoke_subagent",
            "vox_spawn_agent",
            "vox_delegate_task",
            "run_command",
        ];

        let kernel_tools =
            filter_tools_for_privilege_mode(ExecutionPrivilegeMode::KernelLeadHub, &all_tools);
        assert_eq!(
            kernel_tools,
            vec![
                "read_file",
                "Task",
                "invoke_subagent",
                "vox_spawn_agent",
                "vox_delegate_task",
                "run_command",
            ]
        );

        let worker_tools =
            filter_tools_for_privilege_mode(ExecutionPrivilegeMode::UserLeafWorker, &all_tools);
        assert_eq!(
            worker_tools,
            vec![
                "read_file",
                "Edit",
                "Write",
                "edit_file",
                "write_file",
                "vox_write_file",
                "vox_edit_file",
                "vox_patch_file",
                "vox_apply_structured_edit",
                "run_command",
            ]
        );
    }

    #[test]
    fn leaf_worker_prompt_line_cap_enforced() {
        let ok_prompt = "line\n".repeat(150);
        assert!(validate_leaf_worker_prompt_lines(&ok_prompt).is_ok());

        let too_long_prompt = "line\n".repeat(151);
        assert!(validate_leaf_worker_prompt_lines(&too_long_prompt).is_err());
    }

    #[test]
    fn leaf_worker_receipt_validation() {
        let valid = LeafWorkerReceiptV1 {
            schema_version: "v1".to_string(),
            status: "ok".to_string(),
            touched_files: vec!["crates/vox-orchestrator/src/subagent_dispatch.rs".to_string()],
            verification_passed: true,
            artifact_pointer: Some("artifact://1".to_string()),
            summary: "Implemented dispatch limits and verified tests.".to_string(),
        };
        assert!(valid.validate().is_ok());

        let empty_schema = LeafWorkerReceiptV1 {
            schema_version: "   ".to_string(),
            ..valid.clone()
        };
        assert!(empty_schema.validate().is_err());

        let oversized_summary = LeafWorkerReceiptV1 {
            summary: "x".repeat(2001),
            ..valid.clone()
        };
        assert!(oversized_summary.validate().is_err());

        let user_transcript = LeafWorkerReceiptV1 {
            summary: "Summary:\nuser: hello\n".to_string(),
            ..valid.clone()
        };
        assert!(user_transcript.validate().is_err());

        let assistant_transcript = LeafWorkerReceiptV1 {
            summary: "  assistant: sure thing".to_string(),
            ..valid
        };
        assert!(assistant_transcript.validate().is_err());
    }

    #[test]
    fn dispatch_event_has_correct_metric_type() {
        let sig = DispatchSignal::default();
        let ev = SubAgentDispatchEvent::new(DispatchDecision::Inline, &sig, None);
        assert_eq!(ev.metric_type, "orch.subagent.dispatch");
    }

    #[test]
    fn chain_depth_alert_event_has_correct_metric_type() {
        let ev = ChainDepthAlertEvent::new(5, 5, None);
        assert_eq!(ev.metric_type, "orch.subagent.chain_depth_alert");
    }

    #[test]
    fn privilege_mode_strips_expanded_kernel_and_user_tools() {
        let tools = [
            "vox_generate_code",
            "vox_revert_file",
            "vox_terminal_exec",
            "vox_agy_delegate",
            "vox_agy_delegate_batch",
            "vox_submit_task",
            "vox_repo_query_file",
        ];
        let kernel = filter_tools_for_privilege_mode(ExecutionPrivilegeMode::KernelLeadHub, &tools);
        assert!(!kernel.contains(&"vox_generate_code"));
        assert!(!kernel.contains(&"vox_revert_file"));
        assert!(!kernel.contains(&"vox_terminal_exec"));
        assert!(kernel.contains(&"vox_agy_delegate"));
        assert!(kernel.contains(&"vox_submit_task"));
        assert!(kernel.contains(&"vox_repo_query_file"));

        let user = filter_tools_for_privilege_mode(ExecutionPrivilegeMode::UserLeafWorker, &tools);
        assert!(!user.contains(&"vox_agy_delegate"));
        assert!(!user.contains(&"vox_agy_delegate_batch"));
        assert!(!user.contains(&"vox_submit_task"));
        assert!(user.contains(&"vox_generate_code"));
        assert!(user.contains(&"vox_revert_file"));
        assert!(user.contains(&"vox_terminal_exec"));
        assert!(user.contains(&"vox_repo_query_file"));
    }
}
