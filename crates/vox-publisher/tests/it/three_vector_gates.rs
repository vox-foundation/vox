//! End-to-end checks of the three publication gates against local mock scholarly APIs.
//!
//! Vector 1: unresolvable citation, no Socrates evidence -> preflight and worthiness fail.
//! Vector 2: claim whose title matches a returned prior-art work -> novelty fails, link kept.
//! Vector 3: good Socrates evidence and no overlapping prior art -> both pass.
//!
//! Prior art is fetched through `fetch_prior_art_federated` pointed at a local axum server
//! (`PriorArtEndpoints`), so no live OpenAlex/Crossref/Semantic Scholar traffic happens.

use axum::{Json, Router, routing::get};
use serde_json::{Value, json};
use vox_publisher::publication::PublicationManifest;
use vox_publisher::publication_preflight::{
    PreflightProfile, PreflightSeverity, run_preflight_with_worthiness,
};
use vox_publisher::publication_worthiness::{
    PublicationWorthinessContract, WorthinessDecision, load_contract_from_str,
};
use vox_publisher::scientia_evidence::{
    BenchmarkPairSnapshot, EvalGateSnapshot, METADATA_KEY_SCIENTIA_NOVELTY_BUNDLE,
    ScientiaEvidenceContext, SocratesAggregateSnapshot,
};
use vox_publisher::scientia_finding_ledger::NoveltyEvidenceBundleV1;
use vox_publisher::scientia_heuristics::ScientiaHeuristics;
use vox_publisher::scientia_novelty_assess::assess_novelty;
use vox_publisher::scientia_prior_art::{
    PriorArtEndpoints, PriorArtFetchOptions, PriorArtQuery, fetch_prior_art_federated,
};
use vox_publisher::scientific_metadata::{
    EthicsAndImpactAttestation, ReproducibilityAttestation, ScientificAuthor,
    ScientificPublicationMetadata, build_scientia_metadata_json,
};

const CLAIM_TITLE: &str = "Sparse gradient routing improves long context retrieval accuracy";
const PRIOR_ART_URI: &str = "https://openalex.org/W424242";

fn contract() -> PublicationWorthinessContract {
    let yaml = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contracts/scientia/publication-worthiness.default.yaml"
    ));
    load_contract_from_str(yaml).expect("default contract")
}

/// Mock of all three providers. `prior_art_title = None` => every provider returns no works.
async fn spawn_mock(prior_art_title: Option<&'static str>) -> PriorArtEndpoints {
    let openalex = move || async move {
        let results = prior_art_title.map_or_else(Vec::new, |t| {
            vec![json!({
                "id": PRIOR_ART_URI, "display_name": t,
                "publication_year": 2020, "cited_by_count": 12
            })]
        });
        Json(json!({ "results": results }))
    };
    let crossref = move || async move {
        let items = prior_art_title.map_or_else(Vec::new, |t| {
            vec![json!({
                "DOI": "10.1234/prior", "title": [t],
                "issued": { "date-parts": [[2020]] }
            })]
        });
        Json(json!({ "message": { "items": items } }))
    };
    let s2 = move || async move {
        let data = prior_art_title.map_or_else(Vec::new, |t| {
            vec![json!({
                "paperId": "abc123", "title": t, "year": 2020, "citationCount": 3
            })]
        });
        Json(json!({ "data": data }))
    };
    let app = Router::new()
        .route("/openalex", get(openalex))
        .route("/crossref", get(crossref))
        .route("/s2", get(s2));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    PriorArtEndpoints {
        openalex: format!("{base}/openalex"),
        crossref: format!("{base}/crossref"),
        semantic_scholar: format!("{base}/s2"),
    }
}

async fn fetch_bundle(endpoints: PriorArtEndpoints) -> NoveltyEvidenceBundleV1 {
    fetch_prior_art_federated(
        &reqwest::Client::new(),
        "fc.three-vector",
        &PriorArtQuery {
            title: CLAIM_TITLE.into(),
            abstract_text: None,
        },
        vec![],
        PriorArtFetchOptions {
            endpoints: Some(endpoints),
            ..Default::default()
        },
        false,
        &ScientiaHeuristics::default(),
        None,
    )
    .await
    .expect("fetch against local mock")
}

/// Metadata with complete scientific block, optional Socrates evidence, and the fetched bundle.
fn metadata_json(
    evidence: Option<&ScientiaEvidenceContext>,
    bundle: &NoveltyEvidenceBundleV1,
) -> String {
    let sci = ScientificPublicationMetadata {
        authors: vec![ScientificAuthor {
            name: "Ada Lovelace".into(),
            ..Default::default()
        }],
        license_spdx: Some("Apache-2.0".into()),
        funding_statement: Some("None".into()),
        competing_interests_statement: Some("None".into()),
        reproducibility: Some(ReproducibilityAttestation {
            code_repository_url: Some("https://example.org/code".into()),
            ..Default::default()
        }),
        ethics_and_impact: Some(EthicsAndImpactAttestation {
            broader_impact_statement: Some("Low risk.".into()),
            irb_or_human_subjects_note: None,
        }),
        ..Default::default()
    };
    let raw = build_scientia_metadata_json("test", None, Some(&sci), evidence).unwrap();
    let mut v: Value = serde_json::from_str(&raw).unwrap();
    v[METADATA_KEY_SCIENTIA_NOVELTY_BUNDLE] = serde_json::to_value(bundle).unwrap();
    v.to_string()
}

fn manifest(citations_json: &str, metadata_json: String) -> PublicationManifest {
    PublicationManifest {
        publication_id: "pub-three-vector".into(),
        content_type: "scientia".into(),
        source_ref: None,
        title: CLAIM_TITLE.into(),
        author: "Ada Lovelace".into(),
        abstract_text: Some("We show it.".into()),
        body_markdown: "Body.".into(),
        citations_json: Some(citations_json.into()),
        metadata_json: Some(metadata_json),
    }
}

fn good_socrates_evidence() -> ScientiaEvidenceContext {
    ScientiaEvidenceContext {
        socrates_aggregate: Some(SocratesAggregateSnapshot {
            sample_size: 40,
            parsed_metadata_rows: 40,
            mean_hallucination_risk_proxy: 0.05,
            mean_confidence_estimate: 0.95,
            mean_contradiction_ratio: 0.02,
            answer_count: 40,
            ..Default::default()
        }),
        eval_gate: Some(EvalGateSnapshot {
            passed: true,
            gates_failed: 0,
            gates_total: 3,
        }),
        benchmark: Some(BenchmarkPairSnapshot {
            baseline_run_id: Some("base-1".into()),
            candidate_run_id: Some("cand-1".into()),
            pair_complete: true,
            ..Default::default()
        }),
        human_meaningful_advance: true,
        human_ai_disclosure_complete: true,
        ..Default::default()
    }
}

/// Vector 1. The crate has no resolver that checks a well-formed DOI against Crossref, so the
/// expressible form of "unresolvable citation" is a citations payload the preflight cannot
/// parse (-> `citations_json_invalid` -> `claim_evidence_mismatch` red line).
#[tokio::test]
async fn vector1_unresolvable_citation_without_socrates_fails_preflight_and_worthiness() {
    let bundle = fetch_bundle(spawn_mock(None).await).await;
    let m = manifest(
        r#"[{"doi": "10.9999/does-not-exist", "#, // truncated, unparseable
        metadata_json(None, &bundle),
    );
    let r = run_preflight_with_worthiness(&m, PreflightProfile::Default, &contract());
    assert!(!r.ok, "{:?}", r.findings);
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == "citations_json_invalid" && f.severity == PreflightSeverity::Error),
        "{:?}",
        r.findings
    );
    let w = r.worthiness.expect("worthiness attached");
    assert_eq!(w.decision, WorthinessDecision::AbstainDoNotPublish, "{w:?}");
}

/// Vector 1, well-formed variant: valid-looking citations but no Socrates evidence and no
/// human advance attestation must never reach Publish.
#[tokio::test]
async fn vector1_without_socrates_evidence_never_publishes() {
    let bundle = fetch_bundle(spawn_mock(None).await).await;
    let m = manifest(
        r#"[{"doi": "10.9999/does-not-exist"}]"#,
        metadata_json(None, &bundle),
    );
    let r = run_preflight_with_worthiness(&m, PreflightProfile::Default, &contract());
    let w = r.worthiness.expect("worthiness attached");
    assert_ne!(w.decision, WorthinessDecision::Publish, "{w:?}");
}

#[tokio::test]
async fn vector2_title_matching_prior_art_fails_novelty_and_links_it() {
    let bundle = fetch_bundle(spawn_mock(Some(CLAIM_TITLE)).await).await;
    assert!(
        bundle
            .normalized_hits
            .iter()
            .any(|h| h.work_uri == PRIOR_ART_URI),
        "{:?}",
        bundle.normalized_hits
    );
    let a = assess_novelty(
        &bundle,
        2026,
        &vox_scientia::inspect_bridge::NoveltyConfig::default(),
    );
    assert_eq!(a.verdict_kind, "not_novel", "{a:?}");
    assert!(
        a.closest_hit_uri.is_some_and(|u| !u.is_empty()),
        "prior-art link must be in the result"
    );

    // The same bundle blocks at preflight (high lexical overlap is a blocking finding).
    let m = manifest(
        r#"[{"title": "x"}]"#,
        metadata_json(Some(&good_socrates_evidence()), &bundle),
    );
    let r = run_preflight_with_worthiness(&m, PreflightProfile::Default, &contract());
    assert!(!r.ok, "{:?}", r.findings);
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == "novelty_prior_art_high_lexical_overlap"
                && f.severity == PreflightSeverity::Error),
        "{:?}",
        r.findings
    );
}

#[tokio::test]
async fn vector3_good_evidence_and_no_overlap_passes_both() {
    let bundle = fetch_bundle(spawn_mock(None).await).await;
    let a = assess_novelty(
        &bundle,
        2026,
        &vox_scientia::inspect_bridge::NoveltyConfig::default(),
    );
    assert_eq!(a.verdict_kind, "novel", "{a:?}");

    let m = manifest(
        r#"[{"title": "Attention is all you need"}]"#,
        metadata_json(Some(&good_socrates_evidence()), &bundle),
    );
    let r = run_preflight_with_worthiness(&m, PreflightProfile::Default, &contract());
    assert!(r.ok, "{:?}", r.findings);
    let w = r.worthiness.expect("worthiness attached");
    assert_ne!(w.decision, WorthinessDecision::AbstainDoNotPublish, "{w:?}");
}
