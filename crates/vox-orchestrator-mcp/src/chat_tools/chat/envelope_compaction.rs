//! Compaction summary CRUD and section/fact normalization helpers for
//! [`super`] (`PROMPT-OBS-01..06`, `TURN-OBS-06`).

use serde_json::{Value, json};
use vox_orchestrator::{AnchoredSummary, ContextCompactor};

use super::super::super::now_ts;
use super::super::compaction_condense::{load_prior_anchored_summary, save_anchored_summary};
use super::super::conversation::resolve_session_compaction_config;
use super::super::envelope_scrub::{
    scoped_anchored_summary_key, scrub_preview, scrub_text, scrub_value, ts_to_ms,
};
use super::super::hydrate::transcript_scope_id;
use super::{PREVIEW_CAP, ne, ok_json, parse_params};
use crate::server_state::ServerState;

pub(super) fn sum_keys(scope: &str, sid: &str) -> (String, String) {
    (
        format!("compaction_summary:{scope}:{sid}"),
        format!("gui.compaction_summary.{scope}.{sid}"),
    )
}

pub(super) fn read_ctx(state: &ServerState, key: &str) -> Option<String> {
    let h = state.orchestrator.context_handle();
    let g = crate::sync_poison::poison_rw_read(h.read(), "ctx").ok()?;
    g.get(key)
}

pub(super) fn write_ctx(state: &ServerState, key: &str, val: &str) {
    let h = state.orchestrator.context_handle();
    if let Ok(c) = crate::sync_poison::poison_rw_write(h.write(), "ctx") {
        c.set(vox_orchestrator::AgentId(0), key, val, 0);
    }
}

pub(super) async fn read_pref(state: &ServerState, key: &str) -> Option<String> {
    let db = state.db.as_ref()?;
    db.get_user_preference("local_user", key)
        .await
        .map_err(|e| tracing::warn!(error = %e, key, "pref read failed"))
        .ok()?
}

pub(super) async fn read_scoped(
    state: &ServerState,
    sk: &str,
    lk: &str,
    leg: bool,
) -> Option<String> {
    match read_pref(state, sk).await {
        Some(v) => Some(v),
        None if leg => read_pref(state, lk).await,
        None => None,
    }
}

pub(super) fn mk_sec(k: &str, lbl: &str, tok: u64, ch: u64, body: String) -> Value {
    let red = body.contains("[REDACTED");
    json!({"key": k, "label": lbl, "tokens": tok, "chars": ch, "content": body, "redacted": red, "token_estimate": tok, "char_count": ch, "preview": body})
}

pub(super) fn sec(k: &str, lbl: &str, text: &str, ed: bool) -> Value {
    let tok = ContextCompactor::estimate_tokens(text) as u64;
    let ch = text.chars().count() as u64;
    let mut v = mk_sec(k, lbl, tok, ch, scrub_preview(text, PREVIEW_CAP));
    v["editable"] = json!(ed);
    v
}

pub(super) fn sec_i(k: &str, lbl: &str, text: &str, items: Vec<String>) -> Value {
    let mut v = sec(k, lbl, text, true);
    let cleaned: Vec<String> = items.into_iter().map(|s| scrub_text(&s)).collect();
    v["items"] = json!(cleaned);
    v
}

fn sec_obj(k: &str, o: &serde_json::Map<String, Value>) -> Value {
    let num = |a, b| o.get(a).or_else(|| o.get(b)).and_then(Value::as_u64);
    let txt = |a, b| o.get(a).or_else(|| o.get(b)).and_then(Value::as_str);
    let c = txt("content", "preview")
        .map(scrub_text)
        .unwrap_or_default();
    let ch = num("chars", "char_count").unwrap_or(c.chars().count() as u64);
    let tok = num("tokens", "token_estimate").unwrap_or(0);
    let lbl = o.get("label").and_then(Value::as_str).unwrap_or(k);
    let mut v = mk_sec(k, lbl, tok, ch, c);
    if let Some(r) = o.get("redacted").and_then(Value::as_bool) {
        v["redacted"] = json!(r);
    }
    v
}

fn parse_summary(raw: &str) -> Option<(String, Option<u64>)> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(v) = serde_json::from_str::<Value>(t)
        && let Some(s) = v.get("summary_text").and_then(Value::as_str)
    {
        let ts = v.get("updated_at").or_else(|| v.get("updated_at_ms"));
        return ne(Some(s)).map(|c| (c, ts.and_then(Value::as_u64)));
    }
    Some((t.into(), None))
}

pub(super) fn parse_pins(raw: &str) -> Vec<String> {
    let vals: Vec<Value> = serde_json::from_str(raw).unwrap_or_default();
    vals.into_iter()
        .filter_map(|it| {
            ne(it.as_str()).or_else(|| {
                ["value", "label", "id"]
                    .into_iter()
                    .find_map(|f| ne(it[f].as_str()))
            })
        })
        .collect()
}

pub(super) fn extract_facts(mem_raw: &str, excl: &[String], pins: &[String]) -> Vec<Value> {
    let Ok(val) = serde_json::from_str::<Value>(mem_raw) else {
        return vec![];
    };
    let arr = val.pointer("/content/facts").or_else(|| val.get("facts"));
    let Some(facts) = arr.and_then(Value::as_array) else {
        return vec![];
    };
    facts
        .iter()
        .filter_map(|f| {
            let id = ne(f.get("fact_id").or_else(|| f.get("id")).and_then(Value::as_str))?;
            let txt = f.get("text").or_else(|| f.get("content")).and_then(Value::as_str);
            let lbl = f.get("label").and_then(Value::as_str).map(scrub_text);
            let src = f.get("source").and_then(Value::as_str).unwrap_or("memory");
            let exc = excl.iter().any(|e| e == &id);
            let pin = pins.iter().any(|p| p == &id || p == &format!("fact:{id}"));
            Some(json!({"id": id, "label": lbl.unwrap_or_else(|| id.clone()), "source": src, "content": scrub_preview(txt.unwrap_or(""), PREVIEW_CAP), "excluded": exc, "pinned": pin}))
        })
        .collect()
}

pub(super) fn norm_sections(raw: &Value) -> Vec<Value> {
    match raw {
        Value::Array(arr) => arr
            .iter()
            .filter_map(|it| {
                it.as_object()
                    .and_then(|o| Some(sec_obj(o.get("key")?.as_str()?, o)))
            })
            .collect(),
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| match v {
                Value::Number(n) => mk_sec(k, k, n.as_u64().unwrap_or(0), 0, String::new()),
                Value::String(s) => {
                    let c = scrub_text(s);
                    let tok = ContextCompactor::estimate_tokens(&c) as u64;
                    let ch = c.chars().count() as u64;
                    mk_sec(k, k, tok, ch, c)
                }
                Value::Object(o) => sec_obj(k, o),
                _ => mk_sec(k, k, 0, 0, String::new()),
            })
            .collect(),
        _ => vec![],
    }
}

pub(super) async fn load_compaction(
    state: &ServerState,
    scope: &str,
    sid: &str,
) -> (String, Option<AnchoredSummary>, Option<u64>) {
    let (ck, pk) = sum_keys(scope, sid);
    let found = match read_pref(state, &pk).await.and_then(|r| parse_summary(&r)) {
        Some(v) => Some(v),
        None => read_ctx(state, &ck).and_then(|r| parse_summary(&r)),
    };
    let scoped = read_ctx(state, &scoped_anchored_summary_key(scope, sid))
        .and_then(|r| serde_json::from_str::<AnchoredSummary>(&r).ok())
        .filter(|s| !s.is_empty());
    let is_def = scope == state.repository.repository_id.as_str();
    let anchor = scoped.or_else(|| {
        is_def
            .then(|| load_prior_anchored_summary(state, sid).filter(|s| !s.is_empty()))
            .flatten()
    });
    if let Some((txt, ts)) = found {
        let s = anchor.or_else(|| AnchoredSummary::parse_from_llm_output(&txt));
        return (txt, s, ts);
    }
    let txt = anchor
        .as_ref()
        .and_then(AnchoredSummary::to_pinned_system_turn)
        .map_or_else(String::new, |t| t.content);
    (txt, anchor, None)
}

fn comp_json(
    sid: &str,
    scope: &str,
    txt: &str,
    st: Option<&AnchoredSummary>,
    ts: Option<u64>,
    extra: (&str, Value),
) -> Value {
    let tok = ContextCompactor::estimate_tokens(txt);
    let has = !txt.trim().is_empty() || st.is_some();
    let ss = st
        .and_then(|s| serde_json::to_value(s).ok())
        .map(scrub_value)
        .unwrap_or(Value::Null);
    let mut v = json!({"session_id": sid, "scope_id": scope, "has_summary": has, "summary_text": scrub_text(txt), "structured_summary": ss, "token_estimate": tok, "token_count": tok, "updated_at": ts, "updated_at_ms": ts_to_ms(ts)});
    v[extra.0] = extra.1;
    v
}

pub(super) async fn compaction_get_inner(
    state: &ServerState,
    args: Value,
) -> Result<Value, String> {
    let (p, sid) = parse_params(args)?;
    let scope = transcript_scope_id(state, p.project_id.as_deref());
    let (cfg, _) = resolve_session_compaction_config(state, Some(&sid), None).await;
    let (txt, st, ts) = load_compaction(state, &scope, &sid).await;
    Ok(comp_json(
        &sid,
        &scope,
        &txt,
        st.as_ref(),
        ts,
        ("strategy", json!(cfg.strategy.to_string())),
    ))
}

pub(super) async fn compaction_set_inner(
    state: &ServerState,
    args: Value,
) -> Result<Value, String> {
    let (p, sid) = parse_params(args)?;
    let scope = transcript_scope_id(state, p.project_id.as_deref());
    let is_def = scope == state.repository.repository_id.as_str();
    let (ck, pk) = sum_keys(&scope, &sid);
    let ak = scoped_anchored_summary_key(&scope, &sid);
    let trimmed = p.summary_text.as_deref().unwrap_or("").trim();
    if p.reset || trimmed.is_empty() {
        write_ctx(state, &ck, "");
        write_ctx(state, &ak, "");
        if is_def {
            write_ctx(state, &format!("anchored_summary:{sid}"), "");
        }
        if let Some(db) = &state.db {
            db.delete_user_preference("local_user", &pk)
                .await
                .map_err(|e| format!("failed to clear compaction summary in db: {e}"))?;
        }
        return Ok(comp_json(
            &sid,
            &scope,
            "",
            None,
            None,
            ("reset", json!(true)),
        ));
    }
    let ts = now_ts();
    let sum = AnchoredSummary::parse_from_llm_output(trimmed).unwrap_or_else(|| AnchoredSummary {
        intent: vec![trimmed.into()],
        compaction_count: 1,
        ..AnchoredSummary::default()
    });
    if let Ok(aj) = serde_json::to_string(&sum) {
        write_ctx(state, &ak, &aj);
    }
    if is_def {
        save_anchored_summary(state, &sid, &sum);
    }
    let payload = json!({"summary_text": trimmed, "updated_at": ts}).to_string();
    write_ctx(state, &ck, &payload);
    if let Some(db) = &state.db {
        db.set_user_preference("local_user", &pk, &payload)
            .await
            .map_err(|e| format!("failed to persist compaction summary to db: {e}"))?;
    }
    Ok(comp_json(
        &sid,
        &scope,
        trimmed,
        Some(&sum),
        Some(ts),
        ("reset", json!(false)),
    ))
}

/// `vox_chat_compaction_get` — read active compaction summary from `ContextStore` and `VoxDb`.
pub async fn chat_compaction_get(state: &ServerState, args: Value) -> String {
    ok_json(compaction_get_inner(state, args).await)
}

/// `vox_chat_compaction_set` — update or reset the session compaction summary.
pub async fn chat_compaction_set(state: &ServerState, args: Value) -> String {
    ok_json(compaction_set_inner(state, args).await)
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
    async fn compaction_set_get_reset_roundtrip() {
        let s = db_state().await;
        let a = compaction_set_inner(
            &s,
            json!({"session_id":"s1","project_id":"pa","summary_text":"Keep JWT"}),
        )
        .await
        .unwrap();
        let g = compaction_get_inner(&s, json!({"session_id":"s1","project_id":"pa"}))
            .await
            .unwrap();
        assert!(
            a["has_summary"] == true && g["summary_text"] == "Keep JWT" && g["updated_at"].is_u64()
        );
        let r = compaction_set_inner(
            &s,
            json!({"session_id":"s1","project_id":"pa","reset":true}),
        )
        .await
        .unwrap();
        let z = compaction_get_inner(&s, json!({"session_id":"s1","project_id":"pa"}))
            .await
            .unwrap();
        assert!(r["has_summary"] == false && z["summary_text"] == "");
    }

    #[tokio::test]
    async fn compaction_scrubs_secrets_and_isolates_anchored_summary() {
        let s = db_state().await;
        let def = s.repository.repository_id.clone();
        compaction_set_inner(
            &s,
            json!({"session_id":"iso","project_id":def,"summary_text":"Default summary"}),
        )
        .await
        .unwrap();
        let other = compaction_set_inner(&s, json!({"session_id":"iso","project_id":"other-proj","summary_text":"Secret bearer my_secret_tok"})).await.unwrap();
        assert!(
            !other["summary_text"]
                .as_str()
                .unwrap()
                .contains("my_secret_tok")
        );
        assert!(other["updated_at_ms"].is_u64() && other["token_count"].is_u64());
        compaction_set_inner(
            &s,
            json!({"session_id":"iso","project_id":"other-proj","reset":true}),
        )
        .await
        .unwrap();
        assert_eq!(
            load_prior_anchored_summary(&s, "iso")
                .expect("default anchored summary preserved")
                .intent,
            vec!["Default summary".to_string()]
        );
    }
}
