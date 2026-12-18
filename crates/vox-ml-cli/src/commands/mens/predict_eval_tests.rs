use super::*;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use clap::Parser;
use futures_util::stream;
use std::convert::Infallible;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use vox_populi::mens::predict_offline::{GateRefusal, conformance, embedded, kind_enabled};
use vox_populi::mens::predict_set::SetItem;

const SNAPSHOT: &str =
    "hf/hub/models--Qwen--Qwen3.5-0.8B/snapshots/2fc06364715b967f1860aea9cf38778875588b17";

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[derive(Parser)]
struct W {
    #[command(flatten)]
    a: PredictEvalArgs,
}

fn args(extra: &[&str]) -> Result<PredictEvalArgs, clap::Error> {
    let mut v = vec!["x"];
    v.extend_from_slice(extra);
    W::try_parse_from(v).map(|w| w.a)
}

fn ok_args(kind: &str, set: &str, endpoint: &str, root: &Path, more: &[&str]) -> PredictEvalArgs {
    let mut v = vec![
        "--kind",
        kind,
        "--set",
        set,
        "--endpoint",
        endpoint,
        "--model-dir",
        SNAPSHOT,
        "--repo-root",
        root.to_str().unwrap(),
    ];
    v.extend_from_slice(more);
    args(&v).unwrap()
}

// ---- the fake serve --------------------------------------------------------------------------

struct Fake {
    script: Vec<String>,
    fail_at: Option<usize>,
    models: Vec<String>,
    bodies: Mutex<Vec<serde_json::Value>>,
    completions: AtomicUsize,
}

async fn chat(State(f): State<Arc<Fake>>, Json(body): Json<serde_json::Value>) -> Response {
    let idx = f.completions.fetch_add(1, Relaxed);
    f.bodies.lock().unwrap().push(body);
    if f.fail_at == Some(idx) {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let text = f.script.get(idx).cloned().unwrap_or_default();
    let chunk = |delta: serde_json::Value, finish: Option<&str>| {
        let v = serde_json::json!({
            "id": "x", "object": "chat.completion.chunk", "created": 0, "model": "m",
            "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }],
        });
        Ok::<_, Infallible>(Event::default().data(v.to_string()))
    };
    let mut events = vec![chunk(serde_json::json!({ "role": "assistant" }), None)];
    if !text.is_empty() {
        events.push(chunk(serde_json::json!({ "content": text }), None));
    }
    events.push(chunk(serde_json::json!({}), Some("stop")));
    events.push(Ok(Event::default().data("[DONE]")));
    Sse::new(stream::iter(events)).into_response()
}

async fn models(State(f): State<Arc<Fake>>) -> Json<serde_json::Value> {
    let data: Vec<_> = f
        .models
        .iter()
        .map(|m| serde_json::json!({ "id": m }))
        .collect();
    Json(serde_json::json!({ "data": data }))
}

async fn spawn(
    script: Vec<String>,
    fail_at: Option<usize>,
    models_: &[&str],
) -> (String, Arc<Fake>) {
    let fake = Arc::new(Fake {
        script,
        fail_at,
        models: models_.iter().map(|m| m.to_string()).collect(),
        bodies: Mutex::new(Vec::new()),
        completions: AtomicUsize::new(0),
    });
    let app = Router::new()
        .route("/v1/chat/completions", post(chat))
        .route("/v1/models", get(models))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, fake)
}

const SERVED: &str = "qwen3.5-0.8b";

// ---- a temporary workspace root --------------------------------------------------------------

fn temp_root() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut files = vec!["contracts/mens/predict-prompts.v1.json".to_string()];
    for k in Kind::ALL {
        for t in [SetTier::Dev, SetTier::Gate] {
            files.push(set_rel(k, t));
        }
    }
    // Every test starts from an empty result file, whatever the tracked one records.
    std::fs::create_dir_all(dir.path().join("contracts/mens")).unwrap();
    std::fs::write(
        dir.path().join(OFFLINE_REL),
        serde_json::to_string(&OfflineFile::empty()).unwrap(),
    )
    .unwrap();
    for rel in files {
        let to = dir.path().join(&rel);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(workspace().join(&rel), to).unwrap();
    }
    dir
}

fn set_of(root: &Path, kind: Kind, tier: SetTier) -> SetFile {
    parse_set(&std::fs::read_to_string(root.join(set_rel(kind, tier))).unwrap()).unwrap()
}

/// The first reference of every item: scores 1.0 on every item.
fn perfect(set: &SetFile) -> Vec<String> {
    set.items.iter().map(|i| i.references[0].clone()).collect()
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
}

fn offline_text(root: &Path) -> String {
    std::fs::read_to_string(root.join(OFFLINE_REL)).unwrap()
}

// ---- parsing ---------------------------------------------------------------------------------

#[test]
fn a_full_command_line_parses() {
    let a = args(&[
        "--kind",
        "reply_chips",
        "--set",
        "gate",
        "--endpoint",
        "http://127.0.0.1:1",
        "--model-dir",
        "m",
        "--record",
    ])
    .unwrap();
    assert_eq!(
        (a.kind, a.set, a.record),
        (Kind::ReplyChips, SetTier::Gate, true)
    );
    assert_eq!(a.report_out, None);
}

#[test]
fn an_unknown_kind_an_unknown_set_or_a_missing_endpoint_fails_to_parse() {
    let base = ["--endpoint", "http://127.0.0.1:1", "--model-dir", "m"];
    let with = |kind: &str, set: &str| {
        let mut v = vec!["--kind", kind, "--set", set];
        v.extend_from_slice(&base);
        args(&v)
    };
    assert!(with("next_prompt", "dev").is_ok());
    assert!(with("autocomplete", "dev").is_err());
    assert!(with("next_prompt", "test").is_err());
    assert!(args(&["--kind", "next_prompt", "--set", "dev", "--model-dir", "m"]).is_err());
}

// ---- refusals before any request -------------------------------------------------------------

#[test]
fn a_non_loopback_endpoint_is_refused_before_any_request() {
    let root = temp_root();
    let a = ok_args("next_prompt", "dev", "http://10.0.0.1:9", root.path(), &[]);
    let e = rt()
        .block_on(evaluate(&a, root.path()))
        .unwrap_err()
        .to_string();
    assert!(e.contains("refusing endpoint http://10.0.0.1:9"), "{e}");
    assert!(e.contains("host is not loopback"), "{e}");
}

#[test]
fn record_with_the_dev_set_is_refused_before_any_request() {
    rt().block_on(async {
        let root = temp_root();
        let (url, fake) = spawn(vec![], None, &[SERVED]).await;
        let a = ok_args("next_prompt", "dev", &url, root.path(), &["--record"]);
        let e = evaluate(&a, root.path()).await.unwrap_err().to_string();
        assert!(e.contains("gate set only"), "{e}");
        assert_eq!(fake.completions.load(Relaxed), 0);
        assert_eq!(
            offline_text(root.path()),
            serde_json::to_string(&OfflineFile::empty()).unwrap(),
            "a refused run leaves the starting file untouched"
        );
    });
}

#[test]
fn a_model_dir_that_is_not_a_snapshot_or_not_the_pinned_base_is_refused() {
    rt().block_on(async {
        let root = temp_root();
        let (url, fake) = spawn(vec![], None, &[SERVED]).await;
        for dir in [
            "some/plain/directory",
            "hf/hub/models--Other--Model/snapshots/abc",
            "models--Qwen--Qwen3.5-0.8B/snapshots/other-revision",
        ] {
            let mut a = ok_args("next_prompt", "dev", &url, root.path(), &[]);
            a.model_dir = PathBuf::from(dir);
            let e = evaluate(&a, root.path()).await.unwrap_err().to_string();
            assert!(
                e.contains("snapshots") || e.contains("pinned base"),
                "{dir}: {e}"
            );
        }
        assert_eq!(fake.completions.load(Relaxed), 0);
    });
}

#[test]
fn a_set_or_prompts_file_that_differs_from_the_embedded_one_is_refused_before_any_request() {
    rt().block_on(async {
        let (url, fake) = spawn(vec![], None, &[SERVED]).await;
        let root = temp_root();
        let p = root.path().join(set_rel(Kind::NextPrompt, SetTier::Dev));
        let text = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, text.replacen("I extracted", "i extracted", 1)).unwrap();
        let a = ok_args("next_prompt", "dev", &url, root.path(), &[]);
        let e = evaluate(&a, root.path()).await.unwrap_err().to_string();
        assert!(e.contains("differs from the set this build embeds"), "{e}");

        let root = temp_root();
        let p = root.path().join(PROMPTS_REL);
        let text = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, text.replacen("You help", "You assist", 1)).unwrap();
        let a = ok_args("next_prompt", "dev", &url, root.path(), &[]);
        let e = evaluate(&a, root.path()).await.unwrap_err().to_string();
        assert!(e.contains("prompts file differs"), "{e}");
        assert_eq!(fake.completions.load(Relaxed), 0);
    });
}

#[test]
fn an_endpoint_that_does_not_serve_the_pinned_model_is_refused() {
    rt().block_on(async {
        let root = temp_root();
        let (url, fake) = spawn(vec![], None, &["some-other-model"]).await;
        let a = ok_args("next_prompt", "dev", &url, root.path(), &[]);
        let e = evaluate(&a, root.path()).await.unwrap_err().to_string();
        assert!(e.contains("does not serve"), "{e}");
        assert_eq!(fake.completions.load(Relaxed), 0);
    });
}

// ---- running a set ---------------------------------------------------------------------------

/// next_prompt dev with a known outcome: item 1 sits exactly at F1 0.25 (passes), item 2 just
/// under (fails), items 3 to 5 repeat a reference (pass, item 5 with a second line that the
/// single-line cut drops), item 6 is an unterminated reasoning block (empty), the rest are noise.
fn scripted() -> Vec<String> {
    let root = workspace();
    let set = set_of(&root, Kind::NextPrompt, SetTier::Dev);
    let first = |i: usize| set.items[i].references[0].clone();
    let mut s: Vec<String> = vec![
        "Show alpha beta gamma.".into(),
        "Add alpha beta gamma delta".into(),
        first(2),
        first(3),
        format!("{}\nunrelated second line", first(4)),
        "<think>never closed".into(),
    ];
    s.extend(std::iter::repeat_n("zzz qqq".to_string(), 4));
    s
}

#[test]
fn each_request_carries_the_shared_messages_temperature_zero_and_the_kinds_cap() {
    rt().block_on(async {
        let root = temp_root();
        let (url, fake) = spawn(scripted(), None, &[SERVED]).await;
        let a = ok_args("next_prompt", "dev", &url, root.path(), &[]);
        evaluate(&a, root.path()).await.unwrap();
        let set = set_of(root.path(), Kind::NextPrompt, SetTier::Dev);
        let bodies = fake.bodies.lock().unwrap();
        assert_eq!(bodies.len(), set.items.len());
        for (body, item) in bodies.iter().zip(&set.items) {
            let want: Vec<serde_json::Value> =
                build_messages(Kind::NextPrompt, &item.context, None)
                    .into_iter()
                    .map(|m| serde_json::json!({ "role": m.role, "content": m.content }))
                    .collect();
            let got: Vec<serde_json::Value> = body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| serde_json::json!({ "role": m["role"], "content": m["content"] }))
                .collect();
            assert_eq!(got, want, "{}", item.id);
            assert_eq!(body["temperature"], 0.0);
            assert_eq!(body["max_tokens"], Kind::NextPrompt.max_output_tokens());
            assert_eq!(body["model"], SERVED);
        }
    });
}

#[test]
fn the_report_has_one_item_per_set_item_and_the_scripted_pass_count() {
    rt().block_on(async {
        let root = temp_root();
        let (url, _fake) = spawn(scripted(), None, &[SERVED]).await;
        let report_path = root.path().join("out/report.json");
        let a = ok_args(
            "next_prompt",
            "dev",
            &url,
            root.path(),
            &["--report-out", report_path.to_str().unwrap()],
        );
        let (passed, n) = evaluate(&a, root.path()).await.unwrap();
        assert_eq!((passed, n), (4, 10));
        let report: SuiteReport =
            serde_json::from_str(&std::fs::read_to_string(&report_path).unwrap()).unwrap();
        let set = set_of(root.path(), Kind::NextPrompt, SetTier::Dev);
        assert_eq!(report.n, set.items.len());
        let ids: Vec<_> = report.items.iter().map(|i| i.id.as_str()).collect();
        let want: Vec<_> = set.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, want);
        let pass: Vec<bool> = report.items.iter().map(|i| i.passed).collect();
        assert_eq!(pass[..6], [true, false, true, true, true, false]);
        assert!(
            report.items[0].reason.contains("0.250"),
            "{}",
            report.items[0].reason
        );
        assert!(
            report.items[1].reason.contains("0.2"),
            "{}",
            report.items[1].reason
        );
        assert_eq!(report.items[5].reason, "empty filtered prediction");
        assert_eq!(report.suite, "predict_next_prompt");
        assert_eq!(report.inputs["scorer"], SCORER_ID);
        assert_eq!(report.inputs["prompts_blake3"], prompts_blake3());
        assert!(
            !offline_text(root.path()).contains("next_prompt"),
            "no --record, no entry"
        );
    });
}

#[test]
fn a_failed_request_aborts_the_run_and_writes_no_report_and_no_record() {
    rt().block_on(async {
        let root = temp_root();
        let before = offline_text(root.path());
        let (url, fake) = spawn(
            perfect(&set_of(root.path(), Kind::NextPrompt, SetTier::Gate)),
            Some(4),
            &[SERVED],
        )
        .await;
        let a = ok_args("next_prompt", "gate", &url, root.path(), &["--record"]);
        let e = evaluate(&a, root.path()).await.unwrap_err().to_string();
        assert!(e.contains("failed"), "{e}");
        assert_eq!(fake.completions.load(Relaxed), 5, "it stops at the failure");
        assert_eq!(offline_text(root.path()), before);
        let report = root
            .path()
            .join("contracts/reports/predict-offline/next_prompt.gate.v1.json");
        assert!(!report.exists(), "no partial report");
        assert!(!root.path().join("mens").exists());
    });
}

// ---- recording -------------------------------------------------------------------------------

async fn record_gate(root: &Path, kind: Kind, script: Vec<String>) -> (usize, usize) {
    let (url, _fake) = spawn(script, None, &[SERVED]).await;
    let a = ok_args(kind.slug(), "gate", &url, root, &["--record"]);
    evaluate(&a, root).await.unwrap()
}

#[test]
fn record_upserts_one_hash_bound_entry_and_leaves_the_rest_alone() {
    rt().block_on(async {
        let root = temp_root();
        let kind = Kind::LiveGhost;
        // Seed another kind's entry: it must come through byte for byte.
        let seed = {
            let set = set_of(root.path(), Kind::ReplyChips, SetTier::Gate);
            record_gate(root.path(), Kind::ReplyChips, perfect(&set)).await;
            parse_offline(&offline_text(root.path())).unwrap().entries[PREDICT_BASE_PIN]["reply_chips"].clone()
        };
        let set = set_of(root.path(), kind, SetTier::Gate);
        let (passed, n) = record_gate(root.path(), kind, perfect(&set)).await;
        assert_eq!((passed, n), (30, 30));
        let text = offline_text(root.path());
        let file = parse_offline(&text).unwrap();
        assert_eq!(file.entries.len(), 1);
        let kinds = &file.entries[PREDICT_BASE_PIN];
        assert_eq!(kinds.keys().map(String::as_str).collect::<Vec<_>>(), ["live_ghost", "reply_chips"]);
        assert_eq!(kinds["reply_chips"], seed, "the other kind is untouched");
        let e = &kinds["live_ghost"];
        let rel = |p: &str| file_blake3(&root.path().join(p)).unwrap();
        assert_eq!(e.items_blake3, rel(&e.items));
        assert_eq!(e.report_blake3, rel(&e.report));
        assert_eq!(e.prompt_blake3, rel(PROMPTS_REL));
        assert_eq!((e.caps_blake3.as_str(), e.logic_version, e.scorer.as_str()), (caps_blake3().as_str(), LOGIC_VERSION, SCORER_ID));
        assert_eq!((e.n, e.passed, e.pass_rate), (30, 30, 1.0));
        let b = &e.baselines.last_message_echo;
        assert_eq!((b.n, b.passed), (30, echo_passed(kind, &set.items)));
        assert!(text.ends_with('\n'));
        assert_eq!(serde_json::to_string_pretty(&file).unwrap() + "\n", text, "sorted keys, deterministic");
        assert_eq!(kind_enabled(Some(&file), kind, PREDICT_BASE_PIN, &embedded().inputs).map(|s| s.n), Ok(30));
        assert_eq!(conformance(root.path()), Ok(()));
    });
}

#[test]
fn recording_twice_replaces_the_entry() {
    rt().block_on(async {
        let root = temp_root();
        let kind = Kind::NextPrompt;
        let set = set_of(root.path(), kind, SetTier::Gate);
        record_gate(root.path(), kind, perfect(&set)).await;
        let noise = vec!["zzz qqq".to_string(); 30];
        let (passed, _) = record_gate(root.path(), kind, noise).await;
        assert_eq!(passed, 0);
        let file = parse_offline(&offline_text(root.path())).unwrap();
        assert_eq!(file.entries[PREDICT_BASE_PIN].len(), 1);
        let e = &file.entries[PREDICT_BASE_PIN]["next_prompt"];
        assert_eq!((e.passed, e.pass_rate), (0, 0.0));
        assert!(
            kind_enabled(Some(&file), kind, PREDICT_BASE_PIN, &embedded().inputs).is_ok(),
            "no floor"
        );
        assert_eq!(conformance(root.path()), Ok(()));
    });
}

#[test]
fn a_tampered_copy_is_refused_by_the_gate_and_by_the_conformance_check() {
    rt().block_on(async {
        let root = temp_root();
        let kind = Kind::NextPrompt;
        record_gate(
            root.path(),
            kind,
            perfect(&set_of(root.path(), kind, SetTier::Gate)),
        )
        .await;
        let file = parse_offline(&offline_text(root.path())).unwrap();
        let e = file.entries[PREDICT_BASE_PIN]["next_prompt"].clone();

        // One set character changed: the digest the build would embed no longer matches.
        let set_path = root.path().join(&e.items);
        let text = std::fs::read_to_string(&set_path).unwrap();
        std::fs::write(&set_path, text.replacen("I renamed", "i renamed", 1)).unwrap();
        let mut inputs = embedded().inputs.clone();
        inputs.set_blake3[kind.index()] = file_blake3(&set_path).unwrap();
        assert_eq!(
            kind_enabled(Some(&file), kind, PREDICT_BASE_PIN, &inputs),
            Err(GateRefusal::StaleSet)
        );
        let bad = conformance(root.path()).unwrap_err();
        assert!(bad.iter().any(|b| b.contains("items_blake3")), "{bad:?}");
        std::fs::write(&set_path, text).unwrap();
        assert_eq!(conformance(root.path()), Ok(()));

        // One report byte changed.
        let report_path = root.path().join(&e.report);
        let report = std::fs::read_to_string(&report_path).unwrap();
        std::fs::write(&report_path, report.replacen("predict_", "predixt_", 1)).unwrap();
        let bad = conformance(root.path()).unwrap_err();
        assert!(bad.iter().any(|b| b.contains("report_blake3")), "{bad:?}");
        std::fs::write(&report_path, report).unwrap();

        // An entry recorded under another logic version is stale.
        let mut other = file.clone();
        other
            .entries
            .get_mut(PREDICT_BASE_PIN)
            .unwrap()
            .get_mut("next_prompt")
            .unwrap()
            .logic_version += 1;
        assert_eq!(
            kind_enabled(Some(&other), kind, PREDICT_BASE_PIN, &embedded().inputs),
            Err(GateRefusal::StaleLogic)
        );
        let mut other = file;
        other
            .entries
            .get_mut(PREDICT_BASE_PIN)
            .unwrap()
            .get_mut("next_prompt")
            .unwrap()
            .caps_blake3 = "0".repeat(64);
        assert_eq!(
            kind_enabled(Some(&other), kind, PREDICT_BASE_PIN, &embedded().inputs),
            Err(GateRefusal::StaleCaps)
        );
    });
}

#[test]
fn an_entry_for_another_pin_or_an_unsafe_path_fails_conformance() {
    let root = temp_root();
    let mut file = OfflineFile::empty();
    let e = {
        OfflineEntry {
            report: "../outside.json".into(),
            report_blake3: String::new(),
            items: set_rel(Kind::NextPrompt, SetTier::Gate),
            items_blake3: String::new(),
            prompt_blake3: String::new(),
            caps_blake3: String::new(),
            logic_version: 1,
            scorer: SCORER_ID.into(),
            n: 30,
            passed: 0,
            pass_rate: 0.0,
            baselines: Baselines {
                last_message_echo: Baseline {
                    n: 30,
                    passed: 0,
                    pass_rate: 0.0,
                },
            },
            recorded_at: String::new(),
            hardware: String::new(),
            build: String::new(),
        }
    };
    upsert_entry(&mut file, "Other/Model@rev", Kind::NextPrompt, e.clone());
    std::fs::write(
        root.path().join(OFFLINE_REL),
        serde_json::to_string(&file).unwrap(),
    )
    .unwrap();
    assert!(
        conformance(root.path())
            .unwrap_err()
            .iter()
            .any(|b| b.contains("not the pinned base"))
    );
    let mut file = OfflineFile::empty();
    upsert_entry(&mut file, PREDICT_BASE_PIN, Kind::NextPrompt, e);
    std::fs::write(
        root.path().join(OFFLINE_REL),
        serde_json::to_string(&file).unwrap(),
    )
    .unwrap();
    assert!(
        conformance(root.path())
            .unwrap_err()
            .iter()
            .any(|b| b.contains("plain relative path"))
    );
}

#[test]
fn the_committed_offline_file_parses_and_conformance_passes_over_the_tracked_files() {
    let text = offline_text(&workspace());
    parse_offline(&text).unwrap();
    assert_eq!(conformance(&workspace()), Ok(()));
}

#[allow(dead_code)]
fn unused(_: &SetItem) {}
