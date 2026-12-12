//! The `vox_predict_complete` MCP tool: argument parsing and the engine call.
//!
//! The arguments and the result of this tool are never persisted (see `capture_exempt`), and
//! the cloud switch is never an argument: it is read from configuration by
//! `PredictPrivacyCfg::from_env` only (D-664-5).

use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::{Value, json};
use vox_orchestrator::models::ModelRegistry;

use super::PredictKind;
use super::candidate::registry_for;
use super::engine::{
    EngineDeps, OwnedTurn, PredictOutcome, PredictRequest, default_deadline, production_gate, run,
};
use super::memo::Memo;
use super::model_check::ModelCheckCache;
use super::route::PredictPrivacyCfg;
use super::supersede::SupersedeRegistry;
use super::telemetry;
use super::tier_runtime::{TierRuntime, unix_ms};
use crate::chat_tools::chat::hydrate::context_history_or_hydrate;
use crate::params::ToolResult;
use crate::server_state::ServerState;
use crate::session_identity::normalize_chat_session_id;

/// Longest draft the tool accepts (the engine tail-caps it further).
pub const MAX_DRAFT_CHARS: usize = 2000;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawArgs {
    session_id: String,
    kind: String,
    #[serde(default)]
    draft: Option<String>,
    #[serde(default)]
    request_id: Option<u64>,
}

/// Validated tool arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolArgs {
    pub session_id: String,
    pub kind: PredictKind,
    pub draft: Option<String>,
    pub request_id: Option<u64>,
}

/// Parse and validate. The error names the offending field.
pub fn parse_args(args: &Value) -> Result<ToolArgs, String> {
    let raw: RawArgs = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
    if raw.session_id.trim().is_empty() {
        return Err("session_id: must not be empty".to_string());
    }
    let kind = PredictKind::parse(&raw.kind).ok_or_else(|| {
        format!(
            "kind: unknown value `{}`",
            raw.kind.chars().take(40).collect::<String>()
        )
    })?;
    if let Some(d) = &raw.draft {
        if kind != PredictKind::LiveGhost {
            return Err("draft: only allowed with kind live_ghost".to_string());
        }
        if d.chars().count() > MAX_DRAFT_CHARS {
            return Err(format!("draft: longer than {MAX_DRAFT_CHARS} characters"));
        }
    }
    if raw.request_id == Some(0) {
        return Err("request_id: must be at least 1".to_string());
    }
    Ok(ToolArgs {
        session_id: raw.session_id,
        kind,
        draft: raw.draft,
        request_id: raw.request_id,
    })
}

/// The JSON data of a finished request.
#[must_use]
pub fn outcome_json(kind: PredictKind, outcome: &PredictOutcome) -> Value {
    match outcome {
        PredictOutcome::Ok(p) => {
            let mut v = json!({
                "status": "ok",
                "kind": kind.slug(),
                "source": p.source.slug(),
                "tier": p.tier,
                "latency_ms": p.latency_ms,
            });
            if kind == PredictKind::ReplyChips {
                v["chips"] = json!(p.chips);
            } else {
                v["text"] = json!(p.text.clone().unwrap_or_default());
            }
            v
        }
        PredictOutcome::Refused(r) => {
            json!({"status": "refused", "kind": kind.slug(), "reason": r.slug()})
        }
        PredictOutcome::Superseded => json!({"status": "superseded", "kind": kind.slug()}),
        PredictOutcome::Empty => json!({"status": "empty", "kind": kind.slug()}),
    }
}

static MEMO: LazyLock<Memo> = LazyLock::new(Memo::new);
static SUPERSEDE: LazyLock<SupersedeRegistry> = LazyLock::new(SupersedeRegistry::new);
static MODEL_CACHE: LazyLock<ModelCheckCache> = LazyLock::new(ModelCheckCache::new);

fn monotonic_ms() -> u64 {
    static START: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);
    u64::try_from(START.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn owned_history(entries: &[crate::chat_tools::params::ChatTranscriptEntry]) -> Vec<OwnedTurn> {
    entries
        .iter()
        .map(|e| OwnedTurn {
            id: e.id.clone(),
            role: e.role.clone(),
            content: e.content.clone(),
        })
        .collect()
}

/// Handler for `vox_predict_complete`.
pub async fn predict_complete(state: &ServerState, args: Value) -> String {
    let parsed = match parse_args(&args) {
        Ok(p) => p,
        Err(e) => return ToolResult::<()>::err(e).to_json(),
    };
    let (session_id, _) = normalize_chat_session_id(Some(&parsed.session_id));
    let history_key = format!("chat_history:{session_id}");
    let entries = context_history_or_hydrate(state, &history_key, &session_id).await;

    let privacy = PredictPrivacyCfg::from_env();
    // The server registry is only read when the user turned cloud fallback on.
    let server_registry = if privacy.cloud_fallback {
        state
            .orchestrator
            .models_handle()
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    } else {
        ModelRegistry::default()
    };
    let registry = registry_for(&privacy, &server_registry);

    let req = PredictRequest {
        session_id,
        kind: parsed.kind,
        draft: parsed.draft,
        request_id: parsed.request_id,
        history: owned_history(&entries),
    };
    let clock = monotonic_ms;
    let tier = |kind| TierRuntime::global().check(kind, unix_ms());
    let observe = |kind, ttft| TierRuntime::global().observe(kind, ttft, unix_ms());
    let deps = EngineDeps {
        privacy: &privacy,
        registry: &registry,
        gate: &production_gate,
        tier: &tier,
        memo: &MEMO,
        supersede: &SUPERSEDE,
        model_cache: &MODEL_CACHE,
        clock: &clock,
        deadline: default_deadline,
        observe: &observe,
        sink: &telemetry::emit,
    };
    let outcome = run(&req, &deps).await;
    ToolResult::ok(outcome_json(req.kind, &outcome)).to_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::predict::engine::{PredictSource, Prediction, Refusal};

    fn ok(v: Value) -> ToolArgs {
        parse_args(&v).expect("valid args")
    }

    fn err(v: Value) -> String {
        parse_args(&v).expect_err("invalid args")
    }

    #[test]
    fn a_minimal_next_prompt_request_parses() {
        let a = ok(json!({"session_id": "s1", "kind": "next_prompt"}));
        assert_eq!(a.kind, PredictKind::NextPrompt);
        assert_eq!(a.draft, None);
        let a = ok(
            json!({"session_id": "s1", "kind": "live_ghost", "draft": "let me", "request_id": 7}),
        );
        assert_eq!(a.draft.as_deref(), Some("let me"));
        assert_eq!(a.request_id, Some(7));
    }

    #[test]
    fn unknown_properties_are_rejected_and_named_including_any_cloud_switch() {
        for field in ["cloud", "cloud_fallback", "model", "endpoint"] {
            let e = err(json!({"session_id": "s", "kind": "next_prompt", field: true}));
            assert!(e.contains(field), "{field}: {e}");
        }
    }

    #[test]
    fn invalid_values_name_the_offending_field() {
        assert!(err(json!({"kind": "next_prompt"})).contains("session_id"));
        assert!(err(json!({"session_id": "s"})).contains("kind"));
        assert!(err(json!({"session_id": "s", "kind": "poem"})).contains("kind"));
        assert!(err(json!({"session_id": " ", "kind": "next_prompt"})).contains("session_id"));
        assert!(
            err(json!({"session_id": "s", "kind": "next_prompt", "draft": "x"})).contains("draft")
        );
        assert!(
            err(json!({"session_id": "s", "kind": "reply_chips", "draft": "x"})).contains("draft")
        );
        let long = "x".repeat(MAX_DRAFT_CHARS + 1);
        assert!(
            err(json!({"session_id": "s", "kind": "live_ghost", "draft": long})).contains("draft")
        );
        let at_limit = "x".repeat(MAX_DRAFT_CHARS);
        ok(json!({"session_id": "s", "kind": "live_ghost", "draft": at_limit}));
        assert!(
            err(json!({"session_id": "s", "kind": "next_prompt", "request_id": 0}))
                .contains("request_id")
        );
    }

    fn prediction(kind: PredictKind, text: Option<&str>, chips: &[&str]) -> Prediction {
        Prediction {
            kind,
            text: text.map(str::to_string),
            chips: chips.iter().map(|c| c.to_string()).collect(),
            source: PredictSource::Local,
            tier: "local-turn-end",
            model_id: "predict/qwen3.5-0.8b".into(),
            latency_ms: 42,
        }
    }

    #[test]
    fn the_envelope_carries_exactly_one_of_text_or_chips() {
        let v = outcome_json(
            PredictKind::NextPrompt,
            &PredictOutcome::Ok(prediction(PredictKind::NextPrompt, Some("go on"), &[])),
        );
        assert_eq!(v["status"], "ok");
        assert_eq!(v["text"], "go on");
        assert!(v.get("chips").is_none());
        assert_eq!(
            (
                v["source"].as_str(),
                v["tier"].as_str(),
                v["latency_ms"].as_u64()
            ),
            (Some("local"), Some("local-turn-end"), Some(42))
        );
        let v = outcome_json(
            PredictKind::ReplyChips,
            &PredictOutcome::Ok(prediction(PredictKind::ReplyChips, None, &["yes", "no"])),
        );
        assert_eq!(v["chips"], json!(["yes", "no"]));
        assert!(v.get("text").is_none());
    }

    #[test]
    fn refusals_superseded_and_empty_have_their_own_statuses() {
        let r = outcome_json(
            PredictKind::LiveGhost,
            &PredictOutcome::Refused(Refusal::TierOff),
        );
        assert_eq!(
            (r["status"].as_str(), r["reason"].as_str()),
            (Some("refused"), Some("tier_off"))
        );
        assert_eq!(
            outcome_json(PredictKind::LiveGhost, &PredictOutcome::Superseded)["status"],
            "superseded"
        );
        assert_eq!(
            outcome_json(PredictKind::LiveGhost, &PredictOutcome::Empty)["status"],
            "empty"
        );
    }

    #[test]
    fn the_tool_is_routed_has_a_closed_schema_and_is_not_gated() {
        assert!(crate::dispatch_domains::chat_session::handles(
            "vox_predict_complete"
        ));
        let s = crate::input_schemas::tool_input_schema("vox_predict_complete");
        assert_eq!(s["additionalProperties"], json!(false));
        assert_eq!(s["required"], json!(["session_id", "kind"]));
        let kinds: Vec<&str> = PredictKind::ALL.iter().map(|k| k.slug()).collect();
        assert_eq!(s["properties"]["kind"]["enum"], json!(kinds));
        assert_eq!(
            s["properties"]["draft"]["maxLength"],
            json!(MAX_DRAFT_CHARS)
        );
        for forbidden in ["cloud", "cloud_fallback"] {
            assert!(s["properties"].get(forbidden).is_none(), "{forbidden}");
        }
        let plan = crate::floor_gate::plan_gate(
            "vox_predict_complete",
            &json!({"session_id": "s", "kind": "next_prompt"}),
            std::path::Path::new("/tmp/test-repo"),
            crate::permission_modes::PermissionMode::Ask,
        );
        assert!(!plan.gated, "a read-only tool must not park for approval");
    }

    #[tokio::test]
    async fn the_registered_tool_refuses_while_the_hooks_are_closed() {
        let state = ServerState::new_test().await;
        let out = crate::dispatch::handle_tool_call(
            &state,
            "vox_predict_complete",
            json!({"session_id": "tool-sess", "kind": "next_prompt"}),
        )
        .await
        .expect("tool returns an envelope");
        let v: Value = serde_json::from_str(&out).expect("json");
        assert_eq!(v["success"], true, "{out}");
        assert_eq!(v["data"]["status"], "refused");
        assert_eq!(v["data"]["reason"], "gate_no_offline_result");
        let bad = crate::dispatch::handle_tool_call(
            &state,
            "vox_predict_complete",
            json!({"session_id": "tool-sess", "kind": "next_prompt", "cloud_fallback": true}),
        )
        .await
        .expect("envelope");
        let v: Value = serde_json::from_str(&bad).expect("json");
        assert_eq!(v["success"], false);
        assert!(
            v["error"]
                .as_str()
                .unwrap_or_default()
                .contains("cloud_fallback")
        );
    }
}
