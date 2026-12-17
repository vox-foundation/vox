//! The recorded offline result over the tracked files (664-08, PRED-06): the offline file, the
//! per-kind reports, the frozen sets and the prompts agree, and the production gate opens
//! exactly the recorded kinds. These checks hold vacuously over an empty file and become
//! meaningful once a real run is recorded; none of them writes a tracked file.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use vox_orchestrator::models::ModelRegistry;
use vox_orchestrator_mcp::predict::PredictKind;
use vox_orchestrator_mcp::predict::candidate::local_registry;
use vox_orchestrator_mcp::predict::engine::{
    EngineDeps, OwnedTurn, PredictOutcome, PredictRequest, Refusal, TierRefusal, no_observe,
    no_sink, run,
};
use vox_orchestrator_mcp::predict::gate;
use vox_orchestrator_mcp::predict::memo::Memo;
use vox_orchestrator_mcp::predict::model_check::ModelCheckCache;
use vox_orchestrator_mcp::predict::route::{EndpointSource, PredictPrivacyCfg};
use vox_orchestrator_mcp::predict::supersede::SupersedeRegistry;
use vox_populi::mens::predict_base::PREDICT_BASE_PIN;
use vox_populi::mens::predict_core::Kind;
use vox_populi::mens::predict_offline::{self as offline, OfflineEntry};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const OFFLINE_REL: &str = "contracts/mens/predict-offline.v1.json";
const REPORT_DIR_REL: &str = "contracts/reports/predict-offline";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

/// The recorded entries for the pinned base, by kind (empty when nothing is recorded).
fn recorded(root: &Path) -> Vec<(Kind, OfflineEntry)> {
    let text = std::fs::read_to_string(root.join(OFFLINE_REL)).expect("offline file");
    let file = offline::parse_offline(&text).expect("offline file parses");
    let Some(kinds) = file.entries.get(PREDICT_BASE_PIN) else {
        return Vec::new();
    };
    Kind::ALL
        .into_iter()
        .filter_map(|k| kinds.get(k.slug()).map(|e| (k, e.clone())))
        .collect()
}

#[test]
fn the_tracked_files_agree_and_the_gate_enables_exactly_the_recorded_kinds() {
    let root = root();
    offline::conformance(&root).expect("recorded result conforms to the tracked files");
    let recorded = recorded(&root);
    for (k, e) in &recorded {
        // Quoted by the SUMMARY: n, passed, pass_rate and the echo baseline per recorded kind.
        println!(
            "RECORDED {} n={} passed={} pass_rate={} echo_n={} echo_passed={} echo_rate={}",
            k.slug(),
            e.n,
            e.passed,
            e.pass_rate,
            e.baselines.last_message_echo.n,
            e.baselines.last_message_echo.passed,
            e.baselines.last_message_echo.pass_rate,
        );
        assert_eq!(
            gate::production(kind_of(*k)),
            Ok(()),
            "{} is recorded and fresh",
            k.slug()
        );
        assert!(
            root.join(&e.report).is_file(),
            "{} has its report",
            k.slug()
        );
    }
    let recorded_kinds: HashSet<Kind> = recorded.iter().map(|(k, _)| *k).collect();
    for k in Kind::ALL {
        if !recorded_kinds.contains(&k) {
            assert!(
                gate::production(kind_of(k)).is_err(),
                "{} has no recorded result and must stay disabled",
                k.slug()
            );
        }
    }
}

#[test]
fn the_offline_file_has_exactly_the_kinds_that_have_a_report() {
    let root = root();
    let dir = root.join(REPORT_DIR_REL);
    let mut with_report = HashSet::new();
    if dir.is_dir() {
        for f in std::fs::read_dir(&dir).expect("report dir") {
            let name = f.expect("entry").file_name().to_string_lossy().into_owned();
            if let Some(slug) = name.strip_suffix(".v1.json") {
                with_report.insert(Kind::parse(slug).unwrap_or_else(|| panic!("stray {name}")));
            }
        }
    }
    let recorded_kinds: HashSet<Kind> = recorded(&root).iter().map(|(k, _)| *k).collect();
    assert_eq!(recorded_kinds, with_report);
    for (k, e) in recorded(&root) {
        assert_eq!(e.n, 30, "{}: n is the gate set size", k.slug());
    }
}

fn copy_into(root: &Path, tmp: &Path, rel: &str) {
    let to = tmp.join(rel);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(root.join(rel), to).unwrap_or_else(|e| panic!("copy {rel}: {e}"));
}

#[test]
fn a_one_byte_change_to_a_recorded_report_fails_the_conformance_check() {
    let root = root();
    let recorded = recorded(&root);
    let tmp = tempfile::tempdir().expect("tempdir");
    copy_into(&root, tmp.path(), OFFLINE_REL);
    copy_into(&root, tmp.path(), "contracts/mens/predict-prompts.v1.json");
    for (_, e) in &recorded {
        copy_into(&root, tmp.path(), &e.items);
        copy_into(&root, tmp.path(), &e.report);
    }
    // The untouched copy conforms, so the failure below is the byte and nothing else.
    offline::conformance(tmp.path()).expect("an untouched copy conforms");
    for (k, e) in &recorded {
        let p = tmp.path().join(&e.report);
        let original = std::fs::read(&p).unwrap();
        let mut edited = original.clone();
        edited.push(b' ');
        std::fs::write(&p, &edited).unwrap();
        let err = offline::conformance(tmp.path()).expect_err("an edited report must fail");
        assert!(
            err.iter()
                .any(|m| m.starts_with(k.slug()) && m.contains("report_blake3")),
            "{}: {err:?}",
            k.slug()
        );
        std::fs::write(&p, original).unwrap();
    }
}

// ---- unrecorded kinds send nothing ---------------------------------------------------------

fn kind_of(k: Kind) -> PredictKind {
    PredictKind::ALL
        .into_iter()
        .find(|p| p.core() == k)
        .expect("same kinds")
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

async fn serve_production(server: &MockServer, kind: PredictKind) -> PredictOutcome {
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
        gate: &gate::production,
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
async fn every_kind_without_a_recorded_result_makes_zero_requests_through_the_production_gate() {
    let root = root();
    let recorded_kinds: HashSet<Kind> = recorded(&root).iter().map(|(k, _)| *k).collect();
    let server = model_server().await;
    for k in PredictKind::ALL {
        if recorded_kinds.contains(&k.core()) {
            continue;
        }
        let out = serve_production(&server, k).await;
        assert!(
            matches!(out, PredictOutcome::Refused(r) if r == Refusal::GateNoOfflineResult),
            "{k:?}: {out:?}"
        );
    }
    assert_eq!(
        completions(&server).await,
        0,
        "a kind with no recorded result never reaches the model"
    );
}
