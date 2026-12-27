//! Shared Clavis-gated async-safe OpenWiki entailment judge & prose rewriter (`HEAL-01`).

use std::path::Path;
use vox_actor_runtime::llm::{LlmChatMessage, LlmConfig, llm_chat};
use vox_actor_runtime::{ActivityOptions, ActivityResult};
use vox_doc_pipeline::claims::llm_verifier::{
    ClaimEntailmentJudge, DocClaimCandidate, EvidenceSpan, JudgeOutput, validate_jailed_doc_path,
};
pub use vox_doc_pipeline::claims::llm_verifier::{
    build_prompt, build_rewrite_prompt, parse_reply, parse_rewrite_reply,
};
use vox_doc_pipeline::pipeline::openwiki_heal::{
    ProseSectionSlice, SectionProseRewriter, Tier2ProseHealCandidate,
    extract_enclosing_prose_section, synthesize_section_scoped_prose_heal_from_markdown,
};
use vox_secrets::SecretId;

fn has_secret(id: SecretId) -> bool {
    vox_secrets::resolve_secret(id)
        .expose()
        .is_some_and(|v| !v.trim().is_empty())
}

/// True when `cfg` carries an explicit API key or its provider has a non-empty Clavis secret.
#[must_use]
pub fn is_clavis_provider_configured(cfg: &LlmConfig) -> bool {
    if cfg.api_key.as_deref().is_some_and(|k| !k.trim().is_empty()) {
        return true;
    }
    let p = cfg.provider.trim().to_ascii_lowercase();
    if matches!(p.as_str(), "ollama" | "voxlocal" | "omlx" | "omlx_local") {
        return has_secret(SecretId::OllamaUrl) || has_secret(SecretId::VoxPopuliLocalOllamaUrl);
    }
    let id = match p.as_str() {
        "openrouter" => SecretId::OpenRouterApiKey,
        "openai" => SecretId::OpenaiApiKey,
        "gemini" | "google" => SecretId::GeminiApiKey,
        "anthropic" => SecretId::AnthropicApiKey,
        "groq" => SecretId::GroqApiKey,
        "cerebras" => SecretId::CerebrasApiKey,
        "mistral" => SecretId::MistralApiKey,
        "deepseek" => SecretId::DeepSeekApiKey,
        "sambanova" => SecretId::SambaNovaApiKey,
        "hf_router" | "huggingface" | "hf_endpoint" => SecretId::HuggingFaceToken,
        "together" => SecretId::TogetherApiKey,
        "custom" => SecretId::CustomOpenaiApiKey,
        _ => return false,
    };
    has_secret(id)
}

/// Select the registry's NLI-classifier model when a Clavis credential is configured.
#[must_use]
pub fn registry_selected_config() -> Option<LlmConfig> {
    use vox_orchestrator::models::{
        CandidateScope, ModelRegistry, ModelSelectionRequest, SelectionIntent, decide,
        llm_config_for_spec, select_with_default_registry,
    };
    let intent = SelectionIntent::nli_classifier();
    let task = intent.task;
    if let Some(o) = select_with_default_registry(&intent) {
        let cfg = llm_config_for_spec(&o.model_spec, task);
        if is_clavis_provider_configured(&cfg) {
            return Some(cfg);
        }
    }
    let mut req = ModelSelectionRequest::from_intent(intent);
    req.candidate_scope = CandidateScope::CloudOnly;
    let d = decide(&req, &ModelRegistry::from_cache())?;
    let cfg = llm_config_for_spec(&d.outcome.model_spec, task);
    is_clavis_provider_configured(&cfg).then_some(cfg)
}

fn default_cfg() -> LlmConfig {
    registry_selected_config()
        .unwrap_or_else(|| LlmConfig::openrouter(vox_config::model_defaults::CLASSIFIER_FALLBACK))
}

async fn call_llm_async(config: &LlmConfig, prompt: String) -> Option<String> {
    if !is_clavis_provider_configured(config) {
        return None;
    }
    let msgs = vec![LlmChatMessage {
        role: "user".into(),
        content: prompt,
        ..Default::default()
    }];
    match llm_chat(
        &ActivityOptions::new().with_timeout_secs(45),
        msgs,
        config.clone(),
    )
    .await
    {
        ActivityResult::Ok(Ok(r)) => Some(r.content),
        _ => None,
    }
}

fn call_llm_sync(config: &LlmConfig, prompt: String) -> Option<String> {
    if !is_clavis_provider_configured(config) {
        return None;
    }
    std::thread::scope(|s| {
        s.spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .ok()?
                .block_on(call_llm_async(config, prompt))
        })
        .join()
        .ok()
        .flatten()
    })
}

fn finish_judge(prompt_tokens: u64, reply: &str) -> Option<JudgeOutput> {
    let (verdict, rat) = parse_reply(reply)?;
    let rationale = if rat.is_empty() {
        "model verdict without rationale".into()
    } else {
        rat
    };
    Some(JudgeOutput {
        verdict,
        rationale,
        estimated_tokens: prompt_tokens + (reply.len() / 4) as u64,
    })
}

/// Clavis-gated entailment judge backed by `vox_actor_runtime::llm`.
pub struct LlmEntailmentJudge {
    config: LlmConfig,
}

impl LlmEntailmentJudge {
    #[must_use]
    pub fn new(config: LlmConfig) -> Self {
        Self { config }
    }
    #[must_use]
    pub fn from_default_model() -> Self {
        Self::new(default_cfg())
    }
    #[must_use]
    pub fn config(&self) -> &LlmConfig {
        &self.config
    }

    pub async fn judge_async(
        &self,
        claim: &DocClaimCandidate,
        evidence: &[EvidenceSpan],
    ) -> Option<JudgeOutput> {
        let prompt = build_prompt(claim, evidence);
        finish_judge(
            (prompt.len() / 4) as u64,
            &call_llm_async(&self.config, prompt).await?,
        )
    }
}

impl ClaimEntailmentJudge for LlmEntailmentJudge {
    fn judge(&self, claim: &DocClaimCandidate, evidence: &[EvidenceSpan]) -> Option<JudgeOutput> {
        let prompt = build_prompt(claim, evidence);
        finish_judge(
            (prompt.len() / 4) as u64,
            &call_llm_sync(&self.config, prompt)?,
        )
    }
}

/// Clavis-gated Tier-2 section prose rewriter backed by `vox_actor_runtime::llm`.
pub struct LlmSectionProseRewriter {
    config: LlmConfig,
}

impl LlmSectionProseRewriter {
    #[must_use]
    pub fn new(config: LlmConfig) -> Self {
        Self { config }
    }
    #[must_use]
    pub fn from_default_model() -> Self {
        Self::new(default_cfg())
    }
    #[must_use]
    pub fn config(&self) -> &LlmConfig {
        &self.config
    }

    pub async fn rewrite_section_async(
        &self,
        doc_rel_path: &str,
        section: &ProseSectionSlice,
        evidence_citations: &[String],
        evidence_spans: &[EvidenceSpan],
    ) -> Option<String> {
        let p = build_rewrite_prompt(doc_rel_path, section, evidence_citations, evidence_spans);
        parse_rewrite_reply(&call_llm_async(&self.config, p).await?)
    }
}

impl SectionProseRewriter for LlmSectionProseRewriter {
    fn rewrite_section(
        &self,
        doc_rel_path: &str,
        section: &ProseSectionSlice,
        evidence_citations: &[String],
        evidence_spans: &[EvidenceSpan],
    ) -> Option<String> {
        let p = build_rewrite_prompt(doc_rel_path, section, evidence_citations, evidence_spans);
        parse_rewrite_reply(&call_llm_sync(&self.config, p)?)
    }
}

/// Async-native section-scoped Tier-2 prose heal (zero `std::thread::scope` / `block_on`).
pub async fn synthesize_section_scoped_prose_heal_async(
    repo_root: &Path,
    doc_rel_path: &str,
    claim_line: usize,
    evidence_citations: &[String],
    evidence_spans: &[EvidenceSpan],
    rewriter: &LlmSectionProseRewriter,
    judge: Option<&LlmEntailmentJudge>,
) -> Result<Tier2ProseHealCandidate, String> {
    struct PreRewriter(String);
    impl SectionProseRewriter for PreRewriter {
        fn rewrite_section(
            &self,
            _: &str,
            _: &ProseSectionSlice,
            _: &[String],
            _: &[EvidenceSpan],
        ) -> Option<String> {
            Some(self.0.clone())
        }
    }
    struct PreJudge(Option<JudgeOutput>);
    impl ClaimEntailmentJudge for PreJudge {
        fn judge(&self, _: &DocClaimCandidate, _: &[EvidenceSpan]) -> Option<JudgeOutput> {
            self.0.clone()
        }
    }

    let full = validate_jailed_doc_path(repo_root, doc_rel_path)?;
    let md = vox_bounded_fs::read_utf8_path_capped(&full)
        .map_err(|e| format!("failed to read {}: {e}", full.display()))?;
    let sec = extract_enclosing_prose_section(&md, claim_line).ok_or_else(|| {
        format!("failed to extract enclosing prose section at line {claim_line} in {doc_rel_path}")
    })?;
    let repl = rewriter
        .rewrite_section_async(doc_rel_path, &sec, evidence_citations, evidence_spans)
        .await
        .ok_or_else(|| "rewriter yielded no replacement prose".to_string())?;
    let pre_judge = match judge {
        Some(j) => {
            let claim = DocClaimCandidate {
                doc_path: doc_rel_path.into(),
                line: sec.line_start,
                claim_text: repl.clone(),
                symbol_anchors: vec![],
                symbol_span_hash: String::new(),
            };
            Some(PreJudge(j.judge_async(&claim, evidence_spans).await))
        }
        None => None,
    };
    let current_md = vox_bounded_fs::read_utf8_path_capped(&full).map_err(|e| {
        format!(
            "failed to re-read {} for snapshot verification: {e}",
            full.display()
        )
    })?;
    if current_md != md {
        return Err(format!(
            "concurrent disk modification detected for `{doc_rel_path}` while synthesizing prose heal; aborting to prevent splicing onto stale lines"
        ));
    }
    synthesize_section_scoped_prose_heal_from_markdown(
        repo_root,
        doc_rel_path,
        &md,
        claim_line,
        evidence_citations,
        evidence_spans,
        &PreRewriter(repl),
        pre_judge.as_ref().map(|j| j as &dyn ClaimEntailmentJudge),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_string_contains, method};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn clavis_gate_short_circuits_unconfigured_provider_without_network_egress() {
        let mut cfg = LlmConfig::direct("sambanova", "Meta-Llama-3.1-8B-Instruct");
        cfg.api_key = None;
        cfg.base_url = Some("http://127.0.0.1:9/v1/chat/completions".into());
        assert!(!is_clavis_provider_configured(&cfg));

        let t0 = std::time::Instant::now();
        let claim = DocClaimCandidate {
            doc_path: "docs/openwiki/a.md".into(),
            line: 2,
            claim_text: "Timeout is 30 seconds.".into(),
            symbol_anchors: vec![],
            symbol_span_hash: String::new(),
        };
        let ev = vec![EvidenceSpan {
            citation: "[src/lib.rs:L1-L1]".into(),
            text: "pub const TIMEOUT_SECS: u64 = 45;".into(),
        }];
        let sec = ProseSectionSlice {
            line_start: 2,
            line_end: 2,
            section_heading: None,
            prose_text: "Timeout is 30 seconds.".into(),
        };
        assert!(
            LlmEntailmentJudge::new(cfg.clone())
                .judge_async(&claim, &ev)
                .await
                .is_none()
        );
        assert!(
            LlmSectionProseRewriter::new(cfg)
                .rewrite_section_async(
                    "docs/openwiki/a.md",
                    &sec,
                    &["[src/lib.rs:L1-L1]".into()],
                    &ev
                )
                .await
                .is_none()
        );
        assert!(t0.elapsed() < std::time::Duration::from_millis(50));
    }

    #[tokio::test]
    async fn async_judge_rewriter_and_section_heal_execute_over_wiremock_without_block_on() {
        let server = MockServer::start().await;
        let mk = |c: &str| {
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": "ow",
                "model": "m",
                "choices": [{"index": 0, "message": {"role": "assistant", "content": c}, "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 5}
            }))
        };
        Mock::given(method("POST"))
            .and(body_string_contains("EXISTING PROSE:"))
            .respond_with(mk("The timeout is 45 seconds."))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_string_contains("CLAIM ("))
            .respond_with(mk(r#"{"verdict":"verified","rationale":"matches 45"}"#))
            .mount(&server)
            .await;

        let mut cfg = LlmConfig::openai("test-model");
        cfg.api_key = Some("test-key".into());
        cfg.base_url = Some(format!("{}/v1/chat/completions", server.uri()));
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("src")).unwrap();
        std::fs::create_dir_all(tmp.path().join("docs/openwiki")).unwrap();
        std::fs::write(
            tmp.path().join("src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 45;\n",
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("docs/openwiki/timeouts.md"),
            "---\ntitle: Timeouts\nstatus: \"current\"\n---\n\n# Timeouts\n\nThe timeout is 30 seconds.\n",
        )
        .unwrap();

        let ev = vec![EvidenceSpan {
            citation: "[src/lib.rs:L1-L1]".into(),
            text: "pub const TIMEOUT_SECS: u64 = 45;".into(),
        }];
        let judge = LlmEntailmentJudge::new(cfg.clone());
        let rewriter = LlmSectionProseRewriter::new(cfg);
        assert_eq!(
            judge
                .judge_async(
                    &DocClaimCandidate {
                        doc_path: "docs/openwiki/timeouts.md".into(),
                        line: 8,
                        claim_text: "The timeout is 45 seconds.".into(),
                        symbol_anchors: vec![],
                        symbol_span_hash: String::new()
                    },
                    &ev
                )
                .await
                .unwrap()
                .verdict,
            vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Verified
        );
        let cand = synthesize_section_scoped_prose_heal_async(
            tmp.path(),
            "docs/openwiki/timeouts.md",
            8,
            &["[src/lib.rs:L1-L1]".into()],
            &ev,
            &rewriter,
            Some(&judge),
        )
        .await
        .expect("heal");
        assert!(cand.gate_report.passed, "{:?}", cand.gate_report);
        assert!(cand.patched_markdown.contains("The timeout is 45 seconds."));
        let edit = cand.section_edit.expect("section_edit");
        assert_eq!(
            (
                edit.line_start,
                edit.line_end,
                edit.replacement_prose.as_str()
            ),
            (8, 8, "The timeout is 45 seconds.")
        );
    }

    #[tokio::test]
    async fn synthesize_section_scoped_prose_heal_async_fails_closed_on_concurrent_disk_edit() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(body_string_contains("EXISTING PROSE:"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({
                        "id": "ow-race",
                        "model": "m",
                        "choices": [{"index": 0, "message": {"role": "assistant", "content": "The timeout is 45 seconds."}, "finish_reason": "stop"}],
                        "usage": {"prompt_tokens": 10, "completion_tokens": 5}
                    }))
                    .set_delay(std::time::Duration::from_millis(80)),
            )
            .mount(&server)
            .await;

        let mut cfg = LlmConfig::openai("test-model");
        cfg.api_key = Some("test-key".into());
        cfg.base_url = Some(format!("{}/v1/chat/completions", server.uri()));
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("src")).unwrap();
        std::fs::create_dir_all(tmp.path().join("docs/openwiki")).unwrap();
        std::fs::write(
            tmp.path().join("src/lib.rs"),
            "pub const TIMEOUT_SECS: u64 = 45;\n",
        )
        .unwrap();
        let doc_file = tmp.path().join("docs/openwiki/timeouts.md");
        std::fs::write(
            &doc_file,
            "---\ntitle: Timeouts\nstatus: \"current\"\n---\n\n# Timeouts\n\nThe timeout is 30 seconds.\n",
        )
        .unwrap();

        let ev = vec![EvidenceSpan {
            citation: "[src/lib.rs:L1-L1]".into(),
            text: "pub const TIMEOUT_SECS: u64 = 45;".into(),
        }];
        let rewriter = LlmSectionProseRewriter::new(cfg);

        let doc_file_for_mut = doc_file.clone();
        let mutate_task = async move {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            std::fs::write(
                &doc_file_for_mut,
                "---\ntitle: Timeouts\nstatus: \"current\"\n---\n\n# Timeouts\n\nInserted concurrent paragraph.\n\nThe timeout is 30 seconds.\n",
            )
            .unwrap();
        };

        let cits = vec!["[src/lib.rs:L1-L1]".to_string()];
        let (res, ()) = tokio::join!(
            synthesize_section_scoped_prose_heal_async(
                tmp.path(),
                "docs/openwiki/timeouts.md",
                8,
                &cits,
                &ev,
                &rewriter,
                None,
            ),
            mutate_task,
        );
        let err = res.expect_err("concurrent disk edit must fail closed");
        assert!(
            err.contains("concurrent disk modification"),
            "unexpected error: {err}"
        );
    }
}
