//! Entailment judge and Tier-2 section prose rewriter for `vox audit docs`, delegated to the
//! shared Clavis-gated `vox_orchestrator_mcp::openwiki_llm` module (`HEAL-01`).

pub use vox_orchestrator_mcp::openwiki_llm::{
    LlmEntailmentJudge, LlmSectionProseRewriter, is_clavis_provider_configured,
    synthesize_section_scoped_prose_heal_async,
};

#[allow(unused_imports)]
pub(crate) use vox_orchestrator_mcp::openwiki_llm::{
    build_prompt, build_rewrite_prompt, parse_reply, parse_rewrite_reply, registry_selected_config,
};

#[cfg(test)]
mod tests {
    use super::*;
    use vox_doc_pipeline::claims::llm_verifier::{
        ClaimVerdictKind, DocClaimCandidate, EvidenceSpan,
    };
    use vox_doc_pipeline::pipeline::openwiki_heal::ProseSectionSlice;

    #[test]
    fn parses_only_the_three_verdicts_and_ignores_prose_around_json() {
        let (k, r) = parse_reply("Sure! {\"verdict\":\"Verified\",\"rationale\":\"stated\"} done")
            .expect("parse");
        assert_eq!(k, ClaimVerdictKind::Verified);
        assert_eq!(r, "stated");
        assert!(parse_reply("{\"verdict\":\"maybe\"}").is_none());
        assert!(parse_reply("no json here").is_none());
    }

    #[test]
    fn prompt_carries_claim_and_every_evidence_span() {
        let claim = DocClaimCandidate {
            doc_path: "docs/src/a.md".into(),
            line: 4,
            claim_text: "Uses `x/y.rs`.".into(),
            symbol_anchors: vec![],
            symbol_span_hash: String::new(),
        };
        let ev = vec![EvidenceSpan {
            citation: "[x/y.rs:L1-L2]".into(),
            text: "fn a() {}".into(),
        }];
        let p = build_prompt(&claim, &ev);
        assert!(p.contains("docs/src/a.md:4"));
        assert!(p.contains("EVIDENCE [x/y.rs:L1-L2]"));
        assert!(p.contains("fn a() {}"));
    }

    #[test]
    fn rewrite_prompt_carries_section_heading_and_evidence() {
        let sec = ProseSectionSlice {
            line_start: 10,
            line_end: 15,
            section_heading: Some("## Overview".into()),
            prose_text: "Existing outdated paragraph mentioning 32.".into(),
        };
        let ev_citations = vec!["[crates/a/src/lib.rs:L1-L5]".to_string()];
        let ev_spans = vec![EvidenceSpan {
            citation: "[crates/a/src/lib.rs:L1-L5]".into(),
            text: "pub const LIMIT: usize = 33;".into(),
        }];
        let p = build_rewrite_prompt("docs/src/a.md", &sec, &ev_citations, &ev_spans);
        assert!(p.contains("DOCUMENT: docs/src/a.md"));
        assert!(p.contains("SECTION LINES: 10-15"));
        assert!(p.contains("HEADING CONTEXT: ## Overview"));
        assert!(p.contains("Existing outdated paragraph mentioning 32."));
        assert!(p.contains("CITATIONS: [crates/a/src/lib.rs:L1-L5]"));
        assert!(p.contains("pub const LIMIT: usize = 33;"));

        let clean = parse_rewrite_reply("```markdown\nUpdated paragraph mentioning 33.\n```")
            .expect("parse reply");
        assert_eq!(clean, "Updated paragraph mentioning 33.");
    }
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    /// The judge's model comes from the registry's NLI-classifier selection, not a literal.
    #[test]
    fn judge_model_is_registry_selected_when_the_registry_offers_one() {
        if let Some(cfg) = registry_selected_config() {
            assert!(!cfg.model.is_empty());
        }
        // Registry selection is stateful; never compare two selections.
        let judge = LlmEntailmentJudge::from_default_model();
        assert!(!judge.config().model.is_empty());
    }

    #[test]
    fn reexports_match_openwiki_llm_and_gate_unconfigured_provider() {
        let mut cfg = vox_actor_runtime::llm::LlmConfig::direct("sambanova", "test-model");
        cfg.api_key = None;
        assert!(!is_clavis_provider_configured(&cfg));
        let judge: vox_orchestrator_mcp::openwiki_llm::LlmEntailmentJudge =
            LlmEntailmentJudge::new(cfg.clone());
        let rewriter: vox_orchestrator_mcp::openwiki_llm::LlmSectionProseRewriter =
            LlmSectionProseRewriter::new(cfg);
        assert_eq!(judge.config().model, "test-model");
        assert_eq!(rewriter.config().model, "test-model");
    }
}
