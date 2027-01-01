//! Per-turn / per-task Flight Recorder (`HarnessTurnReceiptV1`, `OBS-03..04`).
//!
//! Captures exact stage latencies, token budget breakdown, tool calls/results,
//! compaction outcomes, and spend per turn so every chat/CLI/task run can be
//! inspected directly instead of guessed from logs.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::server_state::ServerState;

pub const HARNESS_TURN_RECEIPT_SCHEMA: &str = "vox.harness_turn_receipt.v1";
const MAX_RECEIPTS_PER_SESSION: usize = 50;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct HarnessStageMs {
    pub mention_expand_ms: u64,
    pub compaction_ms: u64,
    pub retrieval_preamble_ms: u64,
    pub model_resolve_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttft_ms: Option<u64>,
    pub llm_wall_ms: u64,
    pub tool_exec_total_ms: u64,
    pub total_turn_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct HarnessTokenBudget {
    pub system_prompt_est_tokens: usize,
    pub prior_history_tokens_before: usize,
    pub prior_history_tokens_after: usize,
    pub compacted: bool,
    pub observations_masked: usize,
    pub retrieval_preamble_est_tokens: usize,
    pub tool_schema_count: usize,
    pub tool_schema_est_tokens: usize,
    pub wire_prompt_tokens: u64,
    pub wire_cache_read_tokens: u64,
    pub wire_completion_tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ToolCallTraceEntry {
    pub seq: usize,
    pub name: String,
    pub args_preview: String,
    pub duration_ms: u64,
    pub ok: bool,
    pub memo_hit: bool,
    pub result_bytes: usize,
    pub result_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessTurnReceiptV1 {
    pub schema: String,
    pub timestamp_ms: u64,
    pub session_id: String,
    pub turn_id: String,
    pub surface: String,
    pub model_used: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection_reason: Option<String>,
    pub oversight_level: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    pub dry_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_skill: Option<String>,
    pub stage_ms: HarnessStageMs,
    pub token_budget: HarnessTokenBudget,
    #[serde(default)]
    pub tool_calls: Vec<ToolCallTraceEntry>,
    pub pester_auto_replies: usize,
    pub repair_interventions: usize,
}

impl HarnessTurnReceiptV1 {
    /// Human-readable single-paragraph footer for CLI / terminal inspection.
    #[must_use]
    pub fn format_cli_footer(&self) -> String {
        let tools_summary = if self.tool_calls.is_empty() {
            "none".to_string()
        } else {
            self.tool_calls
                .iter()
                .map(|t| {
                    let status = if t.ok { "ok" } else { "err" };
                    format!("{}({status}, {}ms)", t.name, t.duration_ms)
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let cost = self
            .token_budget
            .cost_usd
            .map(|c| format!("${c:.6}"))
            .unwrap_or_else(|| "n/a".to_string());
        let ttft = self
            .stage_ms
            .ttft_ms
            .map(|ms| format!("{ms}ms"))
            .unwrap_or_else(|| "n/a".to_string());
        format!(
            "[receipt {}] model={} oversight={} mode={} dry_run={} tools=[{}] \
             prompt_tok={} cache_read={} out_tok={} cost={} ttft={} total={}ms \
             compacted={} masked={} pester_auto={}",
            self.turn_id,
            self.model_used,
            self.oversight_level,
            self.mode.as_deref().unwrap_or("default"),
            self.dry_run,
            tools_summary,
            self.token_budget.wire_prompt_tokens,
            self.token_budget.wire_cache_read_tokens,
            self.token_budget.wire_completion_tokens,
            cost,
            ttft,
            self.stage_ms.total_turn_ms,
            self.token_budget.compacted,
            self.token_budget.observations_masked,
            self.pester_auto_replies,
        )
    }
}

/// Current epoch timestamp in milliseconds.
#[must_use]
pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Truncate a trace preview cleanly without splitting UTF-8 codepoints.
#[must_use]
pub fn truncate_preview(raw: &str, max_chars: usize) -> String {
    let single_line = raw.replace('\n', "\\n");
    if single_line.chars().count() <= max_chars {
        return single_line;
    }
    let prefix: String = single_line.chars().take(max_chars).collect();
    format!("{prefix}…")
}

fn flight_recorder_key(session_id: &str) -> String {
    format!("flight_recorder:{session_id}")
}

fn env_flight_recorder_path() -> Option<PathBuf> {
    std::env::var("VOX_FLIGHT_RECORDER_PATH")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

/// Append one receipt to the session ring in `ContextStore` and optional JSONL file.
#[allow(dead_code)]
pub fn record_turn_receipt(
    state: &ServerState,
    receipt: &HarnessTurnReceiptV1,
) -> Vec<HarnessTurnReceiptV1> {
    let key = flight_recorder_key(&receipt.session_id);
    let ctx_handle = state.orchestrator.context_handle();
    let mut ring: Vec<HarnessTurnReceiptV1> = Vec::new();
    if let Ok(ctx) = crate::sync_poison::poison_rw_write(ctx_handle.write(), "orchestrator context")
    {
        ring = ctx
            .get(&key)
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        ring.push(receipt.clone());
        if ring.len() > MAX_RECEIPTS_PER_SESSION {
            let excess = ring.len() - MAX_RECEIPTS_PER_SESSION;
            ring.drain(0..excess);
        }
        if let Ok(json) = serde_json::to_string(&ring) {
            ctx.set(vox_orchestrator::AgentId(0), &key, &json, 0);
        }
    }
    if let Some(path) = env_flight_recorder_path() {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(line) = serde_json::to_string(receipt)
            && let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path)
        {
            let _ = writeln!(f, "{line}");
        }
    }
    ring
}

fn receipt_write_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// Append one receipt to `ContextStore`, optional JSONL file, and `state.db` (`user_preferences`)
/// so `vox chat trace <session_id>` works across separate CLI invocations.
pub async fn record_turn_receipt_with_db(state: &ServerState, receipt: &HarnessTurnReceiptV1) {
    let _guard = receipt_write_lock().lock().await;
    let key = flight_recorder_key(&receipt.session_id);
    let mut ring = if let Some(db) = &state.db {
        db.get_user_preference("local_user", &key)
            .await
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Vec<HarnessTurnReceiptV1>>(&raw).ok())
            .unwrap_or_default()
    } else {
        load_session_receipts(state, &receipt.session_id)
    };
    ring.push(receipt.clone());
    if ring.len() > MAX_RECEIPTS_PER_SESSION {
        let excess = ring.len() - MAX_RECEIPTS_PER_SESSION;
        ring.drain(0..excess);
    }
    if let Ok(json) = serde_json::to_string(&ring) {
        let ctx_handle = state.orchestrator.context_handle();
        if let Ok(ctx) =
            crate::sync_poison::poison_rw_write(ctx_handle.write(), "orchestrator context")
        {
            ctx.set(vox_orchestrator::AgentId(0), &key, &json, 0);
        }
        if let Some(db) = &state.db
            && let Err(e) = db.set_user_preference("local_user", &key, &json).await
        {
            tracing::warn!(error = %e, session_id = %receipt.session_id, "flight_recorder: failed to persist receipt ring to db");
        }
    }
    if let Some(path) = env_flight_recorder_path() {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(line) = serde_json::to_string(receipt)
            && let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path)
        {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Load persisted flight-recorder receipts for `session_id` from `ContextStore`.
#[must_use]
pub fn load_session_receipts(state: &ServerState, session_id: &str) -> Vec<HarnessTurnReceiptV1> {
    let key = flight_recorder_key(session_id);
    let ctx_handle = state.orchestrator.context_handle();
    let Ok(ctx) = crate::sync_poison::poison_rw_read(ctx_handle.read(), "orchestrator context")
    else {
        return Vec::new();
    };
    ctx.get(&key)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Load persisted flight-recorder receipts for `session_id`, preferring `state.db` when attached.
pub async fn load_session_receipts_with_db(
    state: &ServerState,
    session_id: &str,
) -> Vec<HarnessTurnReceiptV1> {
    let key = flight_recorder_key(session_id);
    if let Some(db) = &state.db
        && let Ok(Some(raw)) = db.get_user_preference("local_user", &key).await
        && let Ok(ring) = serde_json::from_str::<Vec<HarnessTurnReceiptV1>>(&raw)
    {
        return ring;
    }
    load_session_receipts(state, session_id)
}

/// Estimate JSON schema token count using the shared 4-char heuristic.
#[must_use]
pub fn estimate_tool_defs_tokens(defs: &[vox_actor_runtime::llm::LlmToolDef]) -> usize {
    defs.iter()
        .map(|d| {
            let desc_len = d.description.as_deref().map_or(0, str::len);
            let params_len = serde_json::to_string(&d.parameters).map_or(0, |s| s.len());
            (d.name.len() + desc_len + params_len) / 4 + 4
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_preview_respects_utf8_boundaries() {
        let s = "héllo 🌍 world\nline2";
        let out = truncate_preview(s, 8);
        assert!(out.ends_with('…'));
        assert!(out.starts_with("héllo 🌍"));
    }

    #[tokio::test]
    async fn receipt_round_trips_and_formats_footer() {
        let r = HarnessTurnReceiptV1 {
            schema: HARNESS_TURN_RECEIPT_SCHEMA.to_string(),
            timestamp_ms: 123,
            session_id: "s1".into(),
            turn_id: "t1".into(),
            surface: "cli_chat".into(),
            model_used: "openai/gpt-4.1-mini".into(),
            provider: "openrouter".into(),
            selection_reason: Some("explicit".into()),
            oversight_level: "standard".into(),
            mode: Some("act".into()),
            dry_run: false,
            active_skill: Some("demo".into()),
            stage_ms: HarnessStageMs {
                ttft_ms: Some(110),
                total_turn_ms: 420,
                ..Default::default()
            },
            token_budget: HarnessTokenBudget {
                wire_prompt_tokens: 1200,
                wire_cache_read_tokens: 600,
                wire_completion_tokens: 80,
                cost_usd: Some(0.001234),
                compacted: true,
                observations_masked: 2,
                ..Default::default()
            },
            tool_calls: vec![ToolCallTraceEntry {
                seq: 1,
                name: "vox_repo_query_file".into(),
                args_preview: "{\"path\":\"src/lib.rs\"}".into(),
                duration_ms: 4,
                ok: true,
                memo_hit: false,
                result_bytes: 512,
                result_preview: "fn main()".into(),
            }],
            pester_auto_replies: 1,
            repair_interventions: 0,
        };
        let footer = r.format_cli_footer();
        assert!(footer.contains("model=openai/gpt-4.1-mini"));
        assert!(footer.contains("vox_repo_query_file(ok, 4ms)"));
        assert!(footer.contains("cost=$0.001234"));
        assert!(footer.contains("compacted=true"));
        assert!(footer.contains("pester_auto=1"));
        let state = ServerState::new_test().await;
        record_turn_receipt_with_db(&state, &r).await;
        let loaded = load_session_receipts_with_db(&state, "s1").await;
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0], r);
    }
}
