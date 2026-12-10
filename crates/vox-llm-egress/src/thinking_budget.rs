//! Dialect-specific thinking / reasoning token budget normalization (`INTEL-01b`).
//!
//! Reasoning-capable models across Google Gemini's OpenAI-compatible surface, Anthropic,
//! and OpenAI's `o1`/`o3`/`o4` families count internal CoT / thought tokens against the
//! output token cap or enforce strict cross-field invariants:
//! - **Gemini (`generativelanguage.googleapis.com`)**: internal thought tokens consume
//!   `max_tokens`, starving short (`64`–`256`) JSON/chat completions into empty visible replies.
//! - **Anthropic (`api.anthropic.com`)**: rejects requests with HTTP 400 unless
//!   `max_tokens > thinking.budget_tokens`.
//! - **OpenAI (`api.openai.com`)**: `o1`/`o3`/`o4` reasoning models require
//!   `max_completion_tokens` (rejecting bare `max_tokens`) and need reasoning headroom.

/// Extract the normalized bare model slug (lowercase, without `models/`, `<provider>/`, or `:tag`).
fn bare_model_slug(model: &str) -> &str {
    let trimmed = model.trim();
    let without_models = trimmed.strip_prefix("models/").unwrap_or(trimmed);
    let after_slash = without_models
        .rsplit_once('/')
        .map_or(without_models, |(_, slug)| slug);
    after_slash
        .split_once(':')
        .map_or(after_slash, |(base, _)| base)
}

/// Returns `true` when `model` is an OpenAI `o1` / `o3` / `o4` reasoning family slug.
#[must_use]
pub fn is_openai_o_series_model(model: &str) -> bool {
    let lower = model.to_ascii_lowercase();
    let bare = bare_model_slug(&lower);
    bare == "o1"
        || bare.starts_with("o1-")
        || bare == "o3"
        || bare.starts_with("o3-")
        || bare == "o4"
        || bare.starts_with("o4-")
}

fn has_non_empty_reasoning_effort(body: &serde_json::Value) -> bool {
    match body.get("reasoning_effort") {
        None | Some(serde_json::Value::Null) => false,
        Some(serde_json::Value::String(s)) => !s.trim().is_empty(),
        Some(_) => true,
    }
}

/// Structural detector for thinking / reasoning-capable models or explicit wire reasoning controls.
#[must_use]
pub fn is_thinking_capable_model(model: &str, body: &serde_json::Value) -> bool {
    if has_non_empty_reasoning_effort(body)
        || body.get("thinking").is_some_and(|v| !v.is_null())
        || body.get("reasoning").is_some_and(|v| !v.is_null())
    {
        return true;
    }

    if is_openai_o_series_model(model) {
        return true;
    }

    let lower = model.trim().to_ascii_lowercase();
    const THINKING_MARKERS: &[&str] = &[
        "-4-",
        "-4.",
        "carbon",
        "neon",
        "3.8",
        "3.7",
        "3.5-flash",
        "2.5-flash",
        "-pro",
        "flash-latest",
        "thinking",
        "reasoner",
        "-r1",
        "qwq",
    ];
    THINKING_MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Apply vendor-dialect thinking/reasoning token budget rules in-place on an outbound wire JSON payload.
pub fn apply_dialect_thinking_budget(
    base_url: &str,
    throttle_key: &str,
    model: &str,
    body: &mut serde_json::Value,
) {
    let url_lower = base_url.trim().to_ascii_lowercase();
    let tk_lower = throttle_key.trim().to_ascii_lowercase();
    let model_lower = model.trim().to_ascii_lowercase();

    let is_openrouter = tk_lower == "openrouter" || url_lower.contains("openrouter.ai");
    let is_openai_native =
        !is_openrouter && (tk_lower == "openai" || url_lower.contains("api.openai.com"));
    let is_gemini = tk_lower == "google"
        || tk_lower == "gemini"
        || url_lower.contains("generativelanguage.googleapis.com")
        || model_lower.starts_with("google/")
        || model_lower.starts_with("google-direct/")
        || model_lower.starts_with("gemini-")
        || model_lower.starts_with("models/gemini-")
        || model_lower.contains("/gemini-");
    let is_anthropic = tk_lower == "anthropic"
        || url_lower.contains("anthropic.com")
        || model_lower.starts_with("anthropic/")
        || model_lower.starts_with("claude-")
        || model_lower.contains("/claude-");

    // (a) OpenAI native (`api.openai.com` or `throttle_key == "openai"`): on o1/o3/o4 reasoning
    // models (or explicit non-empty `reasoning_effort`), translate `max_tokens` ->
    // `max_completion_tokens` (removing bare `max_tokens`) and ensure >= 1024 reasoning headroom.
    if is_openai_native {
        let is_reasoning = is_openai_o_series_model(model) || has_non_empty_reasoning_effort(body);
        if is_reasoning && let Some(obj) = body.as_object_mut() {
            let removed_mt = obj.remove("max_tokens").and_then(|v| v.as_u64());
            let existing_mct = obj
                .get("max_completion_tokens")
                .and_then(serde_json::Value::as_u64);
            if let Some(raw_budget) = existing_mct.or(removed_mt) {
                let adjusted = if raw_budget < 1024 {
                    raw_budget.saturating_add(1024)
                } else {
                    raw_budget
                };
                obj.insert(
                    "max_completion_tokens".to_string(),
                    serde_json::json!(adjusted),
                );
            }
        }
        return;
    }

    // (b) Explicit `reasoning_effort` (any non-OpenAI-native route) or thinking-capable Gemini
    // models (direct, custom proxy, or OpenRouter `google/gemini-*`): prevent internal thought
    // tokens from starving short `max_tokens` (< 1024) budgets.
    if (has_non_empty_reasoning_effort(body)
        || (is_gemini && is_thinking_capable_model(model, body)))
        && let Some(mt) = body.get("max_tokens").and_then(serde_json::Value::as_u64)
        && mt < 1024
        && let Some(obj) = body.as_object_mut()
    {
        let boosted = mt.saturating_add(1024).min(4096);
        obj.insert("max_tokens".to_string(), serde_json::json!(boosted));
    }

    // (c) OpenRouter / unified `reasoning.max_tokens` (`r_max`): ensure `max_tokens >= r_max + 512`.
    if let Some(r_max) = body
        .get("reasoning")
        .and_then(|r| r.get("max_tokens"))
        .and_then(serde_json::Value::as_u64)
    {
        let min_required = r_max.saturating_add(512);
        let current_mt = body
            .get("max_tokens")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        if current_mt < min_required
            && let Some(obj) = body.as_object_mut()
        {
            obj.insert("max_tokens".to_string(), serde_json::json!(min_required));
        }
    }

    // (d) Anthropic `thinking.budget_tokens`: guarantee `max_tokens >= thinking.budget_tokens + 512`.
    if (is_anthropic || body.get("thinking").is_some())
        && let Some(budget_tokens) = body
            .get("thinking")
            .and_then(|t| t.get("budget_tokens"))
            .and_then(serde_json::Value::as_u64)
    {
        let min_required = budget_tokens.saturating_add(512);
        let current_mt = body
            .get("max_tokens")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        if current_mt < min_required
            && let Some(obj) = body.as_object_mut()
        {
            obj.insert("max_tokens".to_string(), serde_json::json!(min_required));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const GEMINI_URL: &str =
        "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions";
    const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
    const OPENAI_URL: &str = "https://api.openai.com/v1/chat/completions";
    const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
    const CUSTOM_PROXY_URL: &str = "http://127.0.0.1:8787/v1/chat/completions";

    #[test]
    fn gemini_thinking_models_boost_short_max_tokens_and_preserve_large_caps() {
        for model in [
            "gemini-4-carbon",
            "models/gemini-4-carbon",
            "google-direct/gemini-4-carbon",
            "gemini-4-neon",
            "models/gemini-4-neon",
            "gemini-flash-latest",
            "gemini-pro-latest",
            "gemini-3.8-flash",
            "gemini-3.5-flash",
            // Legacy 2.5 regression coverage for backward-compat dialect normalization
            "gemini-2.5-flash",
            "models/gemini-2.5-flash-thinking",
        ] {
            let mut short_body = json!({
                "model": model,
                "max_tokens": 64
            });
            apply_dialect_thinking_budget(GEMINI_URL, "google", model, &mut short_body);
            assert_eq!(
                short_body["max_tokens"],
                json!(1088),
                "expected 64 + 1024 headroom for {model}"
            );

            let mut mid_body = json!({
                "model": model,
                "max_tokens": 256
            });
            apply_dialect_thinking_budget(GEMINI_URL, "google", model, &mut mid_body);
            assert_eq!(mid_body["max_tokens"], json!(1280));

            let mut large_body = json!({
                "model": model,
                "max_tokens": 2048
            });
            apply_dialect_thinking_budget(GEMINI_URL, "google", model, &mut large_body);
            assert_eq!(
                large_body["max_tokens"],
                json!(2048),
                "budgets >= 1024 must remain untouched"
            );
        }
    }

    #[test]
    fn non_thinking_models_pass_through_unchanged_across_dialects() {
        let mut gemini_plain = json!({
            "model": "gemini-2.0-flash",
            "max_tokens": 64
        });
        apply_dialect_thinking_budget(GEMINI_URL, "google", "gemini-2.0-flash", &mut gemini_plain);
        assert_eq!(gemini_plain["max_tokens"], json!(64));

        let mut openrouter_gemini_plain = json!({
            "model": "google/gemini-2.0-flash",
            "max_tokens": 64
        });
        apply_dialect_thinking_budget(
            OPENROUTER_URL,
            "openrouter",
            "google/gemini-2.0-flash",
            &mut openrouter_gemini_plain,
        );
        assert_eq!(openrouter_gemini_plain["max_tokens"], json!(64));

        let mut openai_plain = json!({
            "model": "gpt-4o",
            "max_tokens": 128
        });
        apply_dialect_thinking_budget(OPENAI_URL, "openai", "gpt-4o", &mut openai_plain);
        assert_eq!(openai_plain["max_tokens"], json!(128));
        assert!(openai_plain.get("max_completion_tokens").is_none());

        let mut anthropic_plain = json!({
            "model": "claude-sonnet-4-6",
            "max_tokens": 256
        });
        apply_dialect_thinking_budget(
            ANTHROPIC_URL,
            "anthropic",
            "claude-sonnet-4-6",
            &mut anthropic_plain,
        );
        assert_eq!(anthropic_plain["max_tokens"], json!(256));
    }

    #[test]
    fn anthropic_thinking_budget_enforces_headroom_above_budget_tokens() {
        let mut under_budget = json!({
            "model": "claude-sonnet-5-5",
            "max_tokens": 1024,
            "thinking": {
                "type": "enabled",
                "budget_tokens": 2048
            }
        });
        apply_dialect_thinking_budget(
            ANTHROPIC_URL,
            "anthropic",
            "claude-sonnet-5-5",
            &mut under_budget,
        );
        assert_eq!(under_budget["max_tokens"], json!(2560));

        let mut missing_max = json!({
            "model": "claude-sonnet-4-6",
            "thinking": {
                "type": "enabled",
                "budget_tokens": 1024
            }
        });
        apply_dialect_thinking_budget(
            CUSTOM_PROXY_URL,
            "anthropic",
            "claude-sonnet-4-6",
            &mut missing_max,
        );
        assert_eq!(missing_max["max_tokens"], json!(1536));

        let mut ample_max = json!({
            "model": "claude-sonnet-4-6",
            "max_tokens": 4096,
            "thinking": {
                "type": "enabled",
                "budget_tokens": 1024
            }
        });
        apply_dialect_thinking_budget(
            ANTHROPIC_URL,
            "anthropic",
            "claude-sonnet-4-6",
            &mut ample_max,
        );
        assert_eq!(ample_max["max_tokens"], json!(4096));
    }

    #[test]
    fn openai_o_series_translates_max_tokens_to_max_completion_tokens_with_headroom() {
        for model in ["o1", "o3-mini", "o4-mini", "openai/o3"] {
            let mut short_body = json!({
                "model": model,
                "max_tokens": 128
            });
            apply_dialect_thinking_budget(OPENAI_URL, "openai", model, &mut short_body);
            assert!(
                short_body.get("max_tokens").is_none(),
                "bare max_tokens must be removed for {model}"
            );
            assert_eq!(short_body["max_completion_tokens"], json!(1152));

            let mut proxy_body = json!({
                "model": model,
                "max_tokens": 128
            });
            apply_dialect_thinking_budget(CUSTOM_PROXY_URL, "openai", model, &mut proxy_body);
            assert!(proxy_body.get("max_tokens").is_none());
            assert_eq!(proxy_body["max_completion_tokens"], json!(1152));

            let mut large_body = json!({
                "model": model,
                "max_tokens": 2048
            });
            apply_dialect_thinking_budget(OPENAI_URL, "openai", model, &mut large_body);
            assert!(large_body.get("max_tokens").is_none());
            assert_eq!(large_body["max_completion_tokens"], json!(2048));
        }
    }

    #[test]
    fn openrouter_and_proxy_routes_enforce_reasoning_max_tokens_and_effort_headroom() {
        // OpenRouter-routed Gemini 4 Carbon/Neon, 3.8/3.5 Flash, and legacy 2.5 boost short max_tokens (< 1024)
        for model in [
            "google/gemini-4-carbon",
            "google/gemini-4-neon",
            "google/gemini-3.8-flash",
            "google/gemini-3.5-flash",
            "google/gemini-2.5-flash",
        ] {
            let mut body = json!({
                "model": model,
                "max_tokens": 128
            });
            apply_dialect_thinking_budget(OPENROUTER_URL, "openrouter", model, &mut body);
            assert_eq!(
                body["max_tokens"],
                json!(1152),
                "expected boost for {model}"
            );
        }

        // Custom proxy URL with throttle_key == "google" also boosts Gemini thinking slugs
        let mut proxy_gemini = json!({
            "model": "gemini-3.8-flash",
            "max_tokens": 100
        });
        apply_dialect_thinking_budget(
            CUSTOM_PROXY_URL,
            "google",
            "gemini-3.8-flash",
            &mut proxy_gemini,
        );
        assert_eq!(proxy_gemini["max_tokens"], json!(1124));

        // `reasoning.max_tokens` (`r_max`) enforces top-level `max_tokens >= r_max + 512`
        let mut under_reasoning = json!({
            "model": "anthropic/claude-sonnet-4.6",
            "max_tokens": 1024,
            "reasoning": { "max_tokens": 2000 }
        });
        apply_dialect_thinking_budget(
            OPENROUTER_URL,
            "openrouter",
            "anthropic/claude-sonnet-4.6",
            &mut under_reasoning,
        );
        assert_eq!(under_reasoning["max_tokens"], json!(2512));

        let mut missing_top_max = json!({
            "model": "google/gemini-4-carbon",
            "reasoning": { "max_tokens": 1500 }
        });
        apply_dialect_thinking_budget(
            CUSTOM_PROXY_URL,
            "openrouter",
            "google/gemini-4-carbon",
            &mut missing_top_max,
        );
        assert_eq!(missing_top_max["max_tokens"], json!(2012));

        // Non-empty `reasoning_effort` boosts short `max_tokens < 1024`, while empty string is ignored
        let mut effort_short = json!({
            "model": "anthropic/claude-sonnet-4.6",
            "max_tokens": 200,
            "reasoning_effort": "high"
        });
        apply_dialect_thinking_budget(
            OPENROUTER_URL,
            "openrouter",
            "anthropic/claude-sonnet-4.6",
            &mut effort_short,
        );
        assert_eq!(effort_short["max_tokens"], json!(1224));

        let mut effort_empty = json!({
            "model": "anthropic/claude-sonnet-4.6",
            "max_tokens": 200,
            "reasoning_effort": "   "
        });
        apply_dialect_thinking_budget(
            OPENROUTER_URL,
            "openrouter",
            "anthropic/claude-sonnet-4.6",
            &mut effort_empty,
        );
        assert_eq!(effort_empty["max_tokens"], json!(200));
    }
}
