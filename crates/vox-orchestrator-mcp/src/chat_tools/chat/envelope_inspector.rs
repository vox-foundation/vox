//! Pre-send context envelope inspector and compaction summary CRUD
//! (`PROMPT-OBS-01..06`, `TURN-OBS-06`).

use serde::Deserialize;
use serde_json::{Value, json};
use vox_orchestrator::{ContextCompactor, session_context_envelope_key};

#[path = "envelope_compaction.rs"]
mod envelope_compaction;

pub use envelope_compaction::{chat_compaction_get, chat_compaction_set};
#[cfg(test)]
use envelope_compaction::{compaction_get_inner, compaction_set_inner, write_ctx};
use envelope_compaction::{
    extract_facts, load_compaction, mk_sec, norm_sections, parse_pins, read_ctx, read_scoped, sec,
    sec_i,
};

use super::super::params::ANTI_LAZINESS_RIDER;
use super::conversation::resolve_session_compaction_config;
use super::envelope_scrub::{
    scoped_context_pins_key, scoped_envelope_ctx_key, scoped_excluded_facts_key, scrub_preview,
    scrub_value,
};
use super::hydrate::{
    context_history_or_hydrate_scoped, load_turn_meta_for_message, scoped_chat_history_key,
    transcript_scope_id,
};
use crate::params::ToolResult;
use crate::server_state::ServerState;

const PREVIEW_CAP: usize = 400;

#[derive(Debug, Default, Deserialize)]
struct Params {
    #[serde(default)]
    session_id: String,
    project_id: Option<String>,
    repository_id: Option<String>,
    #[allow(dead_code)]
    repo_root: Option<String>,
    draft_prompt: Option<String>,
    active_file: Option<String>,
    #[serde(default)]
    context_files: Vec<String>,
    task_ledger_delta: Option<String>,
    turn_id: Option<String>,
    summary_text: Option<String>,
    #[serde(default)]
    reset: bool,
}

fn ne(s: Option<&str>) -> Option<String> {
    s.map(str::trim).filter(|v| !v.is_empty()).map(Into::into)
}
fn ok_json(res: Result<Value, String>) -> String {
    res.map_or_else(
        |e| ToolResult::<Value>::err(e).to_json(),
        |v| ToolResult::ok(v).to_json(),
    )
}
fn parse_params(args: Value) -> Result<(Params, String), String> {
    let p: Params = serde_json::from_value(args).map_err(|e| format!("invalid params: {e}"))?;
    let sid = ne(Some(&p.session_id)).ok_or("session_id must not be empty")?;
    Ok((p, sid))
}
async fn preview_inner(state: &ServerState, args: Value) -> Result<Value, String> {
    let (p, sid) = parse_params(args)?;
    let scope = transcript_scope_id(state, p.project_id.as_deref());
    let leg = scope == state.repository.repository_id.as_str();
    let eff = crate::effective_repo::active_effective_repo(state);
    let repo_id = ne(p.repository_id.as_deref()).unwrap_or_else(|| eff.repository_id.clone());
    let proj_id = ne(p.project_id.as_deref()).or(eff.project_id);
    let (cfg, _) = resolve_session_compaction_config(state, Some(&sid), None).await;
    let ex_key = scoped_excluded_facts_key(&scope, &sid);
    let ex_leg = format!("gui.session_excluded_facts.{sid}");
    let excl: Vec<String> = read_scoped(state, &ex_key, &ex_leg, leg)
        .await
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default();
    let base = |src: &str, total: u64, chars: u64, secs: Vec<Value>| json!({"session_id": sid, "project_id": proj_id, "repository_id": repo_id, "scope_id": scope, "source": src, "strategy": cfg.strategy.to_string(), "total_tokens": total, "total_chars": chars, "total_estimated_tokens": total, "max_context_tokens": cfg.max_context_tokens, "threshold_tokens": cfg.trigger_at(), "sections": secs, "excluded_fact_ids": excl});
    if let Some(tid) = ne(p.turn_id.as_deref())
        && let Some(hist) = load_turn_meta_for_message(state, &scope, &sid, &tid).await
    {
        let rec = hist
            .get("context_envelope_receipt")
            .cloned()
            .unwrap_or_else(|| hist.clone());
        let secs = norm_sections(rec.get("sections").unwrap_or(&Value::Null));
        let sum = |f: &str| secs.iter().map(|s| s[f].as_u64().unwrap_or(0)).sum::<u64>();
        let tok = rec
            .get("total_tokens")
            .or_else(|| rec.get("total_estimated_tokens"));
        let tot = tok.and_then(Value::as_u64).unwrap_or_else(|| sum("tokens"));
        let ch = rec
            .get("total_chars")
            .and_then(Value::as_u64)
            .unwrap_or_else(|| sum("chars"));
        let mut out = base("historical_turn", tot, ch, secs);
        out["turn_id"] = json!(tid);
        out["receipt"] = scrub_value(rec);
        out["turn_meta"] = scrub_value(hist);
        return Ok(out);
    }
    let pol = state.orchestrator_config.effective_socrates_policy();
    let rider = format!(
        "{ANTI_LAZINESS_RIDER}\n\n{}",
        crate::chat_socrates_meta::socrates_system_rider(&pol)
    );
    let sk_id = crate::dispatch::CURRENT_ACTIVE_SKILL_ID
        .try_with(Clone::clone)
        .ok()
        .flatten();
    let sk_id = sk_id.or_else(|| state.active_skill_id.read().clone());
    let (sk_txt, sk_it) = sk_id.map_or((String::new(), vec![]), |sk| {
        let d = state
            .skill_registry
            .list(None)
            .into_iter()
            .find(|m| m.id == sk || m.name == sk);
        (
            d.map_or_else(|| sk.clone(), |m| format!("{}: {}", m.name, m.description)),
            vec![sk],
        )
    });
    let pk = scoped_context_pins_key(&scope, &sid);
    let pk_leg = format!("gui.session_context_pins.{sid}");
    let mut pins = read_scoped(state, &pk, &pk_leg, leg)
        .await
        .map(|r| parse_pins(&r))
        .unwrap_or_default();
    pins.extend(eff.pinned_kb_shards.iter().cloned());
    pins.extend(p.context_files.iter().cloned());
    pins.extend(ne(p.active_file.as_deref()));
    pins.dedup();
    let mem_key = scoped_envelope_ctx_key(&scope, &sid);
    let mem_raw = read_ctx(state, &mem_key)
        .or_else(|| {
            leg.then(|| read_ctx(state, &session_context_envelope_key(&sid)))
                .flatten()
        })
        .unwrap_or_default();
    let facts = extract_facts(&mem_raw, &excl, &pins);
    let (comp_txt, _, _) = load_compaction(state, &scope, &sid).await;
    let hk = scoped_chat_history_key(&scope, &sid);
    let hist = context_history_or_hydrate_scoped(state, &hk, &sid, &scope).await;
    let w_tok = hist
        .iter()
        .fold(0, |a, e| a + ContextCompactor::estimate_tokens(&e.content)) as u64;
    let w_ch = hist.iter().fold(0, |a, e| a + e.content.chars().count()) as u64;
    let w_p = hist.last().map_or_else(String::new, |e| {
        format!("{} msg; ({}): {}", hist.len(), e.role, e.content)
    });
    let sp = scrub_preview(&w_p, PREVIEW_CAP);
    let mut mem_sec = sec_i(
        "memory_and_kb_facts",
        "Memory & KB facts",
        &mem_raw,
        excl.clone(),
    );
    mem_sec["facts"] = json!(facts);
    let mut win_sec = mk_sec("message_window", "Message window", w_tok, w_ch, sp);
    win_sec["message_count"] = json!(hist.len());
    win_sec["editable"] = json!(false);
    let ledger = p.task_ledger_delta.as_deref().unwrap_or("").trim();
    let si = &eff.scoped_instructions;
    let secs = vec![
        sec("system_rider", "System rider", &rider, false),
        sec("scoped_instructions", "Scoped instructions", si, true),
        sec_i("active_skills", "Active skills", &sk_txt, sk_it),
        sec_i("pinned_context", "Pinned context", &pins.join(", "), pins),
        sec("task_ledger_delta", "Task ledger delta", ledger, true),
        mem_sec,
        sec("compaction_summary", "Compaction summary", &comp_txt, true),
        win_sec,
    ];
    let draft_tok = p
        .draft_prompt
        .as_deref()
        .map_or(0, ContextCompactor::estimate_tokens) as u64;
    let total = secs
        .iter()
        .fold(draft_tok, |a, s| a + s["tokens"].as_u64().unwrap_or(0));
    let chars = secs.iter().map(|s| s["chars"].as_u64().unwrap_or(0)).sum();
    let mut out = base("live_draft", total, chars, secs);
    out["draft_prompt_tokens"] = json!(draft_tok);
    out["facts"] = json!(facts);
    Ok(out)
}
/// `vox_chat_preview_context_envelope` — inspect live pre-send sections or a historical turn receipt.
pub async fn chat_preview_context_envelope(state: &ServerState, args: Value) -> String {
    ok_json(preview_inner(state, args).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn db_state() -> ServerState {
        let mut s = ServerState::new_test().await;
        let db = vox_db::VoxDb::connect(vox_db::DbConfig::Memory)
            .await
            .unwrap();
        s.db = Some(std::sync::Arc::new(db));
        s
    }
    #[tokio::test]
    async fn blank_session_id_rejected() {
        let s = ServerState::new_test().await;
        for b in ["", "   "] {
            assert!(preview_inner(&s, json!({"session_id": b})).await.is_err());
            assert!(
                compaction_get_inner(&s, json!({"session_id": b}))
                    .await
                    .is_err()
            );
            assert!(
                compaction_set_inner(&s, json!({"session_id": b}))
                    .await
                    .is_err()
            );
        }
    }
    #[tokio::test]
    async fn preview_scrubs_historical_turn_secrets() {
        let s = db_state().await;
        let rec = json!({"total_estimated_tokens": 120, "sections": {"system_rider": {"token_estimate": 50, "preview": "sk_live_abcdef1234567890"}}, "note": "Basic YWJjOmRlZg=="}).to_string();
        write_ctx(&s, "context_envelope_receipt:other-proj:iso:t1", &rec);
        let hist = preview_inner(
            &s,
            json!({"session_id":"iso","project_id":"other-proj","turn_id":"t1"}),
        )
        .await
        .unwrap();
        let rendered = serde_json::to_string(&hist).unwrap();
        assert!(!rendered.contains("sk_live_abcdef1234567890"), "{rendered}");
        assert!(!rendered.contains("YWJjOmRlZg=="), "{rendered}");
    }
    #[tokio::test]
    async fn preview_emits_canonical_fields_and_structured_facts_without_bleed() {
        let s = db_state().await;
        let env = json!({"content": {"facts": [{"fact_id": "f-1", "label": "Use nextest", "text": "Run cargo nextest", "source": "memory"}]}}).to_string();
        write_ctx(&s, &scoped_envelope_ctx_key("pa", "s-facts"), &env);
        let pa = preview_inner(&s, json!({"session_id":"s-facts","project_id":"pa"}))
            .await
            .unwrap();
        assert!(pa["total_tokens"].is_u64() && pa["total_chars"].is_u64());
        assert_eq!(pa["facts"].as_array().unwrap().len(), 1);
        assert_eq!(pa["facts"][0]["id"], "f-1");
        let first_sec = &pa["sections"].as_array().unwrap()[0];
        assert!(
            first_sec["tokens"].is_u64()
                && first_sec["chars"].is_u64()
                && first_sec["content"].is_string()
        );
        let pb = preview_inner(&s, json!({"session_id":"s-facts","project_id":"pb"}))
            .await
            .unwrap();
        assert!(pb["facts"].as_array().unwrap().is_empty());
    }
}
