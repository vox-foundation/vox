//! End-to-end speech-to-code orchestration: transcribe (optional) then `vox_generate_code` with shared session/correlation metadata.

use std::io::Write;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::compiler_tools;
use crate::oratio_tools::{parse_profile, parse_route_mode};
use crate::server_state::ServerState;
use crate::workspace_path;

fn resolve_audio_path(state: &ServerState, path: &str) -> PathBuf {
    workspace_path::resolve_under_repository_root(state, path)
}

fn normalize_speech_trace_failure_category(raw: &str) -> String {
    match raw {
        "acoustic" | "lexical" | "syntactic" | "semantic" | "orchestration" | "unknown" => {
            raw.to_string()
        }
        // KPI / repair taxonomy → speech_trace.schema.json enum
        "surface_contract" => "syntactic".to_string(),
        "repair_stall" => "orchestration".to_string(),
        _ => "unknown".to_string(),
    }
}

/// True when `vox_speech_to_code` should dispatch through the `.vox` compiler codegen loop
/// (`compiler_tools::generate_vox_code`), and false when it should generate polyglot source
/// directly in the resolved target language (`ORATIO-03`).
#[must_use]
pub fn should_use_vox_compiler_codegen(
    domain: vox_speech::refine::DomainMode,
    explicit_target_language: Option<&str>,
    active_file: Option<&str>,
) -> bool {
    // Tier 0: explicit `target_language` always takes precedence over active file or workspace.
    if let Some(lang) = explicit_target_language
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return matches!(
            lang.to_ascii_lowercase().as_str(),
            "vox" | "vox_app" | "vox-lang" | "vox_lang"
        );
    }
    // Tier 1: active file extension (case-insensitive via `DomainMode::from_path`).
    if let Some(file) = active_file.map(str::trim).filter(|s| !s.is_empty())
        && let Some(file_domain) = vox_speech::refine::DomainMode::from_path(file)
    {
        return file_domain == vox_speech::refine::DomainMode::Vox;
    }
    // Tier 2: resolved workspace/oratio domain (only explicit/resolved Vox triggers `.vox` compiler).
    matches!(domain, vox_speech::refine::DomainMode::Vox)
}

/// `vox_speech_to_code`: exactly one of `path` (workspace-relative audio/transcript) or `prompt` (plain text).
/// Runs Oratio when `path` is set, then invokes `.vox` codegen or language-targeted codegen depending
/// on the resolved workspace/file/domain context (`ORATIO-03`).
/// Optionally emits one line of JSONL matching `speech_trace.schema.json` core fields to `emit_trace_path`.
pub async fn speech_to_code(state: &ServerState, args: Value) -> anyhow::Result<String> {
    let path = args
        .get("path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());
    let prompt_in = args
        .get("prompt")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());

    let correlation = vox_speech::trace::new_correlation_id();
    let session_trace = args
        .get("session_id")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| correlation.clone());

    let language_hint = args
        .get("language_hint")
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned);
    let explicit_target_language = args
        .get("target_language")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let rtc = vox_speech::OratioRuntimeConfig::resolve();
    let (mut resolved_domain, ide_ctx) =
        super::oratio_tools::resolve_oratio_domain_and_ide_context(state, &args, &rtc);
    if let Some(ref lang) = explicit_target_language
        && let Some(parsed) = vox_speech::refine::DomainMode::from_label(lang)
    {
        resolved_domain = parsed;
    }

    let (raw_text, refined_text, confidence, n_best, from_path) = match (path, prompt_in) {
        (None, None) => {
            anyhow::bail!("provide exactly one of `path` or `prompt`");
        }
        (Some(_), Some(_)) => {
            anyhow::bail!("provide only one of `path` or `prompt`, not both");
        }
        (Some(p), None) => {
            let full = resolve_audio_path(state, p);
            let debug_parser = args
                .get("debug_parser_payload")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut ctx = vox_speech::refine::CorrectionContext::from_runtime(
                &rtc,
                parse_profile(&args),
                debug_parser,
            );
            ctx.domain = resolved_domain;
            let detail = super::oratio_tools::transcribe_path_via_plugin(
                &full,
                &ctx,
                language_hint.as_deref(),
            )?;
            (
                detail.raw_text,
                detail.refined_text,
                detail.confidence,
                detail.n_best,
                true,
            )
        }
        (None, Some(pr)) => (
            pr.to_string(),
            pr.to_string(),
            1.0_f32,
            None::<Vec<String>>,
            false,
        ),
    };

    let route = if from_path
        && args
            .get("include_route")
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    {
        Some(vox_speech::route_transcript_with_options(
            parse_route_mode(&args),
            session_trace.as_str(),
            refined_text.as_str(),
            confidence,
            &rtc,
            &ide_ctx,
        ))
    } else {
        None
    };

    let use_vox_compiler = should_use_vox_compiler_codegen(
        resolved_domain,
        explicit_target_language.as_deref(),
        ide_ctx.active_file.as_deref(),
    );
    let target_lang_label = explicit_target_language
        .as_deref()
        .unwrap_or(resolved_domain.as_str())
        .to_string();

    let gen_parsed: Value = if use_vox_compiler {
        let mut gen_map = serde_json::Map::new();
        gen_map.insert("prompt".to_string(), Value::String(refined_text.clone()));
        if let Some(v) = args.get("validate") {
            gen_map.insert("validate".to_string(), v.clone());
        }
        if let Some(v) = args.get("max_retries") {
            gen_map.insert("max_retries".to_string(), v.clone());
        }
        if let Some(v) = args.get("session_id") {
            gen_map.insert("session_id".to_string(), v.clone());
        }
        if let Some(v) = args.get("output_surface_mode") {
            gen_map.insert("output_surface_mode".to_string(), v.clone());
        }
        let gen_json =
            compiler_tools::generate_vox_code(state, Value::Object(gen_map.clone())).await;
        serde_json::from_str(&gen_json).unwrap_or_else(|_| json!({ "raw": gen_json }))
    } else {
        let sys_prompt = format!(
            "You are an expert {target_lang_label} engineer. Generate complete, idiomatic {target_lang_label} code for the user's dictated request. Do NOT emit `.vox` syntax. Output valid {target_lang_label} code directly."
        );
        match crate::llm_bridge::call_llm(
            state,
            &sys_prompt,
            &refined_text,
            Some(session_trace.as_str()),
            Some(0.2),
            None,
            None,
            Some(refined_text.as_str()),
        )
        .await
        {
            Ok((code, model_used, tokens)) => json!({
                "success": true,
                "data": {
                    "code": code,
                    "language": target_lang_label,
                    "model_used": model_used,
                    "tokens": tokens,
                    "validated_with_vox_compiler": false,
                }
            }),
            Err(e) => json!({
                "success": false,
                "error": e,
                "data": {
                    "language": target_lang_label,
                    "validated_with_vox_compiler": false,
                }
            }),
        }
    };

    let compile_ok = gen_parsed
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let failure_category = if compile_ok {
        None
    } else if from_path && confidence < rtc.routing.tool_route_min_confidence {
        Some("acoustic")
    } else {
        Some("orchestration")
    };

    let repair_attempts = gen_parsed
        .pointer("/meta/runtime_generation_kpi/attempts")
        .and_then(|v| v.as_u64())
        .or_else(|| {
            gen_parsed
                .pointer("/meta/repair/attempts")
                .and_then(|v| v.as_u64())
        })
        .map(|u| u as i64)
        .unwrap_or(0);

    let kpi_failure = gen_parsed
        .pointer("/meta/runtime_generation_kpi/failure_category")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let diagnostics_snapshot = gen_parsed
        .pointer("/meta/diagnostics_snapshot")
        .cloned()
        .filter(|v| !v.is_null());

    let trace_failure = if compile_ok {
        None
    } else {
        let merged = kpi_failure
            .or_else(|| failure_category.map(str::to_string))
            .unwrap_or_else(|| "unknown".to_string());
        Some(normalize_speech_trace_failure_category(&merged))
    };

    let mut trace = json!({
        "schema_version": "1",
        "session_id": session_trace,
        "correlation_id": correlation,
        "domain_mode": resolved_domain.as_str(),
        "target_language": target_lang_label,
        "raw_transcript": raw_text,
        "refined_transcript": refined_text,
        "transcript_alternatives": n_best,
        "intent_action": route.as_ref().map(|r| r.action.clone()),
        "repair_attempts": repair_attempts,
        "compile_ok": compile_ok,
    });
    if let Some(ds) = diagnostics_snapshot {
        trace["diagnostics_snapshot"] = ds;
    }
    if let Some(fc) = trace_failure {
        trace["failure_category"] = json!(fc);
    }
    if let Some(evidence) = gen_parsed.get("meta") {
        trace["codegen_meta"] = evidence.clone();
    }

    if let Some(out) = args
        .get("emit_trace_path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        let dest = workspace_path::resolve_under_repository_root(state, out);
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&dest)?;
        writeln!(f, "{}", trace)?;
    }

    let mut response = json!({
        "correlation_id": correlation,
        "domain_mode": resolved_domain.as_str(),
        "target_language": target_lang_label,
        "transcript": {
            "raw_text": raw_text,
            "refined_text": refined_text,
            "confidence": confidence,
            "n_best": n_best,
        },
        "route": route,
        "generate": gen_parsed,
        "speech_trace": trace,
    });

    if !compile_ok {
        response["note"] =
            json!("Codegen failed; see generate.error and speech_trace.failure_category");
    }

    Ok(serde_json::to_string(&response)?)
}

#[cfg(test)]
mod tests {
    use super::should_use_vox_compiler_codegen;
    use vox_speech::refine::DomainMode;

    #[test]
    fn speech_to_code_only_forces_vox_compiler_for_vox_targets() {
        assert!(should_use_vox_compiler_codegen(DomainMode::Vox, None, None));
        assert!(should_use_vox_compiler_codegen(
            DomainMode::Python,
            None,
            Some("src/app.vox")
        ));
        assert!(should_use_vox_compiler_codegen(
            DomainMode::Python,
            None,
            Some("src/App.VOX")
        ));
        assert!(!should_use_vox_compiler_codegen(
            DomainMode::Python,
            None,
            None
        ));
        assert!(!should_use_vox_compiler_codegen(
            DomainMode::TypeScript,
            None,
            None
        ));
        assert!(!should_use_vox_compiler_codegen(
            DomainMode::Rust,
            None,
            Some("src/lib.rs")
        ));
        assert!(!should_use_vox_compiler_codegen(
            DomainMode::General,
            Some("python"),
            None
        ));
        assert!(!should_use_vox_compiler_codegen(
            DomainMode::General,
            None,
            None
        ));
        assert!(!should_use_vox_compiler_codegen(
            DomainMode::Auto,
            None,
            None
        ));
        assert!(should_use_vox_compiler_codegen(
            DomainMode::General,
            Some("vox"),
            None
        ));
        // Explicit `target_language` beats non-Vox `active_file`
        assert!(should_use_vox_compiler_codegen(
            DomainMode::Vox,
            Some("vox"),
            Some("src/lib.rs")
        ));
        assert!(!should_use_vox_compiler_codegen(
            DomainMode::Vox,
            Some("python"),
            Some("src/app.vox")
        ));
    }
}
