//! Secret scrubbing, safe preview truncation, timestamp normalization, and
//! project-scoped context/preference key builders for prompt envelope inspection
//! (`PROMPT-OBS-01..06`).

use serde_json::Value;
use vox_orchestrator::session_context_envelope_key;

const SECRET_PREFIXES: &[(&str, usize)] = &[
    ("github_pat_", 16),
    ("sk_live_", 12),
    ("sk_test_", 12),
    ("rk_live_", 12),
    ("glpat-", 16),
    ("xoxb-", 16),
    ("xoxp-", 16),
    ("xoxa-", 16),
    ("xoxs-", 16),
    ("tvly-", 12),
    ("pplx-", 12),
    ("ghp_", 16),
    ("gho_", 16),
    ("ghu_", 16),
    ("ghs_", 16),
    ("ghr_", 16),
    ("gsk_", 12),
    ("hf_", 12),
    ("sk-", 12),
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 16),
];

fn find_auth_header(rest: &str) -> Option<(usize, usize, &'static str)> {
    const SCHEMES: &[(&str, &str)] = &[
        ("bearer ", "Bearer [REDACTED]"),
        ("basic ", "Basic [REDACTED]"),
    ];
    let bytes = rest.as_bytes();
    let mut best: Option<(usize, usize, &'static str)> = None;
    for (idx, _) in rest.char_indices() {
        if idx > 0 {
            let prev = bytes[idx - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' || prev == b'-' {
                continue;
            }
        }
        let tail = &rest[idx..];
        for &(kw, repl) in SCHEMES {
            if tail.len() >= kw.len()
                && tail.as_bytes()[..kw.len()].eq_ignore_ascii_case(kw.as_bytes())
            {
                match best {
                    Some((pos, _, _)) if pos <= idx => {}
                    _ => best = Some((idx, kw.len(), repl)),
                }
            }
        }
    }
    best
}

fn find_secret_prefix(rest: &str) -> Option<(usize, usize)> {
    let bytes = rest.as_bytes();
    let mut best: Option<(usize, usize)> = None;
    for &(prefix, min) in SECRET_PREFIXES {
        let mut search_from = 0;
        while let Some(rel) = rest[search_from..].find(prefix) {
            let pos = search_from + rel;
            let left_ok = pos == 0 || {
                let prev = bytes[pos - 1];
                !(prev.is_ascii_alphanumeric() || prev == b'_' || prev == b'-')
            };
            if left_ok {
                match best {
                    Some((best_pos, _)) if best_pos <= pos => {}
                    _ => best = Some((pos, min)),
                }
                break;
            }
            search_from = pos + 1;
        }
    }
    best
}

/// Scrub resolved Clavis secrets, case-insensitive Bearer/Basic auth headers, and API key prefixes.
pub(crate) fn scrub_text(raw: &str) -> String {
    let clavis_scrubbed = vox_secrets::scrub_resolved_secrets(raw);
    let (mut out, mut rest) = (
        String::with_capacity(clavis_scrubbed.len()),
        clavis_scrubbed.as_str(),
    );
    while !rest.is_empty() {
        let auth = find_auth_header(rest).map(|(p, slen, repl)| (p, true, slen, 0usize, repl));
        let key =
            find_secret_prefix(rest).map(|(p, min)| (p, false, 0usize, min, "[REDACTED_KEY]"));
        let Some((pos, is_auth, scheme_len, min_len, repl)) =
            auth.into_iter().chain(key).min_by_key(|t| t.0)
        else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..pos]);
        let after = &rest[pos + scheme_len..];
        let stop = after.find(|c: char| {
            if is_auth {
                c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';')
            } else {
                !(c.is_ascii_alphanumeric() || c == '-' || c == '_')
            }
        });
        let len = stop.unwrap_or(after.len());
        if is_auth {
            if len > 0 {
                out.push_str(repl);
            } else {
                out.push_str(&rest[pos..pos + scheme_len]);
            }
        } else if len >= min_len {
            out.push_str(repl);
        } else {
            out.push_str(&after[..len]);
        }
        rest = &after[len..];
    }
    out
}

/// Recursively scrub string values inside a JSON payload.
pub(crate) fn scrub_value(val: Value) -> Value {
    match val {
        Value::String(s) => Value::String(scrub_text(&s)),
        Value::Array(arr) => Value::Array(arr.into_iter().map(scrub_value).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, scrub_value(v))).collect())
        }
        other => other,
    }
}

/// Scrub API keys / auth headers / Clavis secrets and truncate safely on UTF-8 char boundaries.
pub(crate) fn scrub_preview(raw: &str, max_chars: usize) -> String {
    let out = scrub_text(raw);
    if out.chars().count() <= max_chars {
        return out;
    }
    format!(
        "{}...[truncated]",
        out.chars().take(max_chars).collect::<String>()
    )
}

/// Normalize a Unix timestamp (seconds or milliseconds) to milliseconds.
pub(crate) fn ts_to_ms(ts: Option<u64>) -> Option<u64> {
    ts.map(|v| {
        if v > 1_000_000_000_000 {
            v
        } else {
            v.saturating_mul(1000)
        }
    })
}

pub(crate) fn scoped_anchored_summary_key(scope: &str, sid: &str) -> String {
    format!("anchored_summary:{scope}:{sid}")
}

pub(crate) fn scoped_excluded_facts_key(scope: &str, sid: &str) -> String {
    format!("gui.session_excluded_facts.{scope}.{sid}")
}

pub(crate) fn scoped_context_pins_key(scope: &str, sid: &str) -> String {
    format!("gui.session_context_pins.{scope}.{sid}")
}

pub(crate) fn scoped_envelope_ctx_key(scope: &str, sid: &str) -> String {
    session_context_envelope_key(&format!("{scope}:{sid}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scrub_preview_redacts_secrets_and_truncates_utf8() {
        let out = scrub_preview(
            "Bearer tok_secret_99 sk-abcdefghijklmnop ghp_0123456789abcdef",
            200,
        );
        for k in [
            "tok_secret_99",
            "sk-abcdefghijklmnop",
            "ghp_0123456789abcdef",
        ] {
            assert!(!out.contains(k));
        }
        let b = scrub_preview(&"é".repeat(40), 10);
        assert!(
            out.contains("Bearer [REDACTED]")
                && out.contains("[REDACTED_KEY]")
                && b.ends_with("...[truncated]")
                && b.chars().count() == 24
        );
    }

    #[test]
    fn scrub_text_handles_case_insensitive_auth_and_extended_prefixes() {
        let raw = concat!(
            "bearer lower_tok Basic dXNlcjpwYXNz ",
            "github_pat_0123456789abcdef hf_0123456789abcd ",
            "gsk_0123456789abcd tvly-0123456789abcd sk_live_0123456789abcd",
        );
        let out = scrub_text(raw);
        for leaked in [
            "lower_tok",
            "dXNlcjpwYXNz",
            "github_pat_0123456789abcdef",
            "hf_0123456789abcd",
            "gsk_0123456789abcd",
            "tvly-0123456789abcd",
            "sk_live_0123456789abcd",
        ] {
            assert!(!out.contains(leaked), "leaked {leaked} in {out}");
        }
        assert!(out.contains("Bearer [REDACTED]"), "{out}");
        assert!(out.contains("Basic [REDACTED]"), "{out}");
        assert_eq!(
            scrub_text("subbasic token remains"),
            "subbasic token remains"
        );
    }

    #[test]
    fn scrub_text_enforces_left_word_boundary_for_secret_prefixes() {
        let benign =
            "task-0123456789abcdef my_hf_0123456789abcd disk-0123456789abcd foo-sk-0123456789abcd";
        assert_eq!(scrub_text(benign), benign);

        let mixed = "task-0123456789abcdef sk-0123456789abcdef";
        assert_eq!(scrub_text(mixed), "task-0123456789abcdef [REDACTED_KEY]");

        let json_env_header = r#"{"k":"sk-0123456789abcdef"} HF_TOKEN=hf_0123456789abcd Authorization: ghp_0123456789abcdef"#;
        let out = scrub_text(json_env_header);
        for leaked in [
            "sk-0123456789abcdef",
            "hf_0123456789abcd",
            "ghp_0123456789abcdef",
        ] {
            assert!(!out.contains(leaked), "leaked {leaked} in {out}");
        }
        assert_eq!(
            out,
            r#"{"k":"[REDACTED_KEY]"} HF_TOKEN=[REDACTED_KEY] Authorization: [REDACTED_KEY]"#
        );
    }

    #[test]
    fn scrub_value_and_scoped_helpers_work() {
        let cleaned = scrub_value(json!({
            "nested": ["Bearer my_tok", {"k": "ghp_0123456789abcdef"}],
            "n": 7
        }));
        assert_eq!(cleaned["nested"][0], "Bearer [REDACTED]");
        assert_eq!(cleaned["nested"][1]["k"], "[REDACTED_KEY]");
        assert_eq!(cleaned["n"], 7);
        assert_eq!(ts_to_ms(Some(42)), Some(42_000));
        assert_eq!(ts_to_ms(Some(1_700_000_000_123)), Some(1_700_000_000_123));
        assert_eq!(
            scoped_anchored_summary_key("pa", "s1"),
            "anchored_summary:pa:s1"
        );
        assert_eq!(
            scoped_excluded_facts_key("pa", "s1"),
            "gui.session_excluded_facts.pa.s1"
        );
        assert_eq!(
            scoped_context_pins_key("pa", "s1"),
            "gui.session_context_pins.pa.s1"
        );
        assert_eq!(
            scoped_envelope_ctx_key("pa", "s1"),
            session_context_envelope_key("pa:s1")
        );
    }
}
