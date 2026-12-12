//! The offline-result gate in front of the engine (664-07, PRED-06): a valid recorded result
//! serves its kind, a result with one changed digest refuses it, and the refused request never
//! reaches the model.

use std::time::Duration;

use vox_orchestrator::models::ModelRegistry;
use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::candidate::local_registry;
use vox_orchestrator_mcp::predict::engine::{
    EngineDeps, GateFn, OwnedTurn, PredictOutcome, PredictRequest, Refusal, TierRefusal,
    no_observe, no_sink, run,
};
use vox_orchestrator_mcp::predict::gate::{self, gate_with};
use vox_orchestrator_mcp::predict::memo::Memo;
use vox_orchestrator_mcp::predict::model_check::ModelCheckCache;
use vox_orchestrator_mcp::predict::route::{EndpointSource, PredictPrivacyCfg};
use vox_orchestrator_mcp::predict::supersede::SupersedeRegistry;
use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_core::{Kind, LOGIC_VERSION, caps_blake3, prompts_blake3};
use vox_populi::mens::predict_offline::{
    Baseline, Baselines, EmbeddedInputs, OfflineEntry, OfflineFile,
};
use vox_populi::mens::predict_score::SCORER_ID;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn hex(c: char) -> String {
    c.to_string().repeat(64)
}

fn inputs() -> EmbeddedInputs {
    EmbeddedInputs {
        prompts_blake3: prompts_blake3(),
        caps_blake3: caps_blake3(),
        logic_version: LOGIC_VERSION,
        set_blake3: [hex('a'), hex('b'), hex('c')],
        set_n: [30; 3],
    }
}

fn entry(kind: Kind) -> OfflineEntry {
    let i = inputs();
    OfflineEntry {
        report: "r.json".into(),
        report_blake3: hex('r'),
        items: "s.json".into(),
        items_blake3: i.set_blake3[kind.index()].clone(),
        prompt_blake3: i.prompts_blake3,
        caps_blake3: i.caps_blake3,
        logic_version: LOGIC_VERSION,
        scorer: SCORER_ID.into(),
        n: 30,
        passed: 12,
        pass_rate: 0.4,
        baselines: Baselines {
            last_message_echo: Baseline {
                n: 30,
                passed: 3,
                pass_rate: 0.1,
            },
        },
        recorded_at: "t".into(),
        hardware: "h".into(),
        build: "b".into(),
    }
}

/// A result file that records only `kind`.
fn file_text(kind: Kind, edit: impl FnOnce(&mut OfflineEntry)) -> String {
    let mut e = entry(kind);
    edit(&mut e);
    let mut f = OfflineFile::empty();
    f.entries
        .entry(PREDICT_BASE_PIN.into())
        .or_default()
        .insert(kind.slug().into(), e);
    serde_json::to_string(&f).unwrap()
}

async fn model_server() -> MockServer {
    let server = MockServer::start().await;
    let sse = format!(
        "data: {}\n\ndata: [DONE]\n\n",
        serde_json::json!({"choices": [{"delta": {"content": "Sounds good."}}]})
    );
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(serde_json::json!({"data": [{"id": "qwen3.5-0.8b"}]}).to_string()),
        )
        .mount(&server)
        .await;
    server
}

async fn completions(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .expect("request recording is on")
        .iter()
        .filter(|r| r.url.path() == "/v1/chat/completions")
        .count()
}

fn live_tier(_: PredictKind) -> Result<&'static str, TierRefusal> {
    Ok("local-live")
}

async fn serve(server: &MockServer, gate: &GateFn, kind: PredictKind) -> PredictOutcome {
    let privacy = PredictPrivacyCfg {
        cloud_fallback: false,
        privacy_any: true,
        local_endpoint: Some(server.uri()),
        endpoint_source: EndpointSource::Configured,
    };
    let registry: ModelRegistry = local_registry();
    let (supersede, cache, memo) = (
        SupersedeRegistry::new(),
        ModelCheckCache::new(),
        Memo::new(),
    );
    let clock = || 0_u64;
    let deps = EngineDeps {
        privacy: &privacy,
        registry: &registry,
        gate,
        tier: &live_tier,
        memo: &memo,
        supersede: &supersede,
        model_cache: &cache,
        clock: &clock,
        deadline: |_| Duration::from_secs(30),
        observe: &no_observe,
        sink: &no_sink,
    };
    let req = PredictRequest {
        session_id: "s".into(),
        kind,
        draft: (kind == PredictKind::LiveGhost).then(|| "let me ".to_string()),
        request_id: None,
        history: vec![OwnedTurn {
            id: "a1".into(),
            role: "assistant".into(),
            content: "The migration finished without errors.".into(),
        }],
    };
    run(&req, &deps).await
}

#[tokio::test]
async fn a_valid_recorded_result_serves_its_kind_and_only_its_kind() {
    let server = model_server().await;
    let text = file_text(Kind::NextPrompt, |_| {});
    let gate = gate_with(Some(&text), inputs());
    let out = serve(&server, &gate, PredictKind::NextPrompt).await;
    assert!(matches!(out, PredictOutcome::Ok(_)), "{out:?}");
    assert_eq!(completions(&server).await, 1);
    for k in [PredictKind::LiveGhost, PredictKind::ReplyChips] {
        assert_eq!(
            serve(&server, &gate, k).await,
            PredictOutcome::Refused(Refusal::GateNoOfflineResult),
            "{k:?}"
        );
    }
    assert_eq!(completions(&server).await, 1, "refused kinds send nothing");
}

#[tokio::test]
async fn a_result_with_one_changed_digest_refuses_the_kind_before_any_request() {
    let server = model_server().await;
    let cases: [(&str, Box<dyn FnOnce(&mut OfflineEntry)>, Refusal); 5] = [
        (
            "set",
            Box::new(|e| e.items_blake3 = hex('x')),
            Refusal::GateStale,
        ),
        (
            "prompt",
            Box::new(|e| e.prompt_blake3 = hex('x')),
            Refusal::GateStale,
        ),
        (
            "caps",
            Box::new(|e| e.caps_blake3 = hex('x')),
            Refusal::GateStale,
        ),
        (
            "logic",
            Box::new(|e| e.logic_version += 1),
            Refusal::GateStale,
        ),
        (
            "scorer",
            Box::new(|e| e.scorer = "other".into()),
            Refusal::GateStale,
        ),
    ];
    for (name, edit, want) in cases {
        let text = file_text(Kind::NextPrompt, edit);
        let gate = gate_with(Some(&text), inputs());
        assert_eq!(
            serve(&server, &gate, PredictKind::NextPrompt).await,
            PredictOutcome::Refused(want),
            "{name}"
        );
    }
    assert_eq!(completions(&server).await, 0);
}

#[tokio::test]
async fn a_missing_unparseable_or_inconsistent_file_refuses_every_kind() {
    let server = model_server().await;
    let inconsistent = file_text(Kind::NextPrompt, |e| e.pass_rate = 0.9);
    let cases: [(Option<&str>, Refusal); 3] = [
        (None, Refusal::GateNoOfflineResult),
        (Some("{ not json"), Refusal::GateUnreadable),
        (Some(&inconsistent), Refusal::GateUnreadable),
    ];
    for (text, want) in cases {
        let gate = gate_with(text, inputs());
        assert_eq!(
            serve(&server, &gate, PredictKind::NextPrompt).await,
            PredictOutcome::Refused(want),
            "{text:?}"
        );
    }
    assert_eq!(completions(&server).await, 0);
}

// ---- the production gate over the file this build embeds -----------------------------------

#[tokio::test]
async fn the_production_gate_refuses_every_kind_over_the_committed_file_with_zero_requests() {
    let server = model_server().await;
    for k in PredictKind::ALL {
        assert_eq!(
            serve(&server, &gate::production, k).await,
            PredictOutcome::Refused(Refusal::GateNoOfflineResult),
            "{k:?}"
        );
    }
    assert_eq!(completions(&server).await, 0, "a closed gate sends nothing");
    assert_eq!(
        vox_populi::mens::predict_offline::parse_offline(
            vox_populi::mens::predict_offline::embedded().offline_text
        ),
        Ok(OfflineFile::empty()),
        "the committed file records no result, and no number is invented"
    );
}

/// The MCP crate cannot call the recording command (no crate edge to the CLI), so the valid
/// result is built by hand from the digests this build embeds; the CLI crate's tests prove the
/// recording path produces exactly such an entry.
#[tokio::test]
async fn a_result_bound_to_the_embedded_inputs_opens_its_kind_only() {
    let server = model_server().await;
    let embedded = vox_populi::mens::predict_offline::embedded();
    let mut e = entry(Kind::ReplyChips);
    e.items_blake3 = embedded.inputs.set_blake3[Kind::ReplyChips.index()].clone();
    let mut f = OfflineFile::empty();
    f.entries
        .entry(PREDICT_BASE_PIN.into())
        .or_default()
        .insert(Kind::ReplyChips.slug().into(), e);
    let text = serde_json::to_string(&f).unwrap();
    let gate = gate_with(Some(&text), embedded.inputs.clone());
    assert_eq!(gate(PredictKind::ReplyChips), Ok(()));
    for k in [PredictKind::NextPrompt, PredictKind::LiveGhost] {
        assert_eq!(
            gate(k),
            Err(vox_orchestrator_mcp::predict::engine::GateRefusal::NoOfflineResult)
        );
    }
    // The same entry over a stale set digest refuses before any request.
    let mut stale = embedded.inputs.clone();
    stale.set_blake3[Kind::ReplyChips.index()] = hex('z');
    let gate = gate_with(Some(&text), stale);
    assert_eq!(
        serve(&server, &gate, PredictKind::ReplyChips).await,
        PredictOutcome::Refused(Refusal::GateStale)
    );
    assert_eq!(completions(&server).await, 0);
}
