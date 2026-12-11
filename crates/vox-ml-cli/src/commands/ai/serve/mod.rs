//! Native inference server for serving trained Vox Mens models.
//!
//! Provides a minimal HTTP API compatible with the OpenAI `/v1/completions`
//! schema, backed by the native Burn model loaded from a checkpoint.
//!
//! ## Architecture
//!
//! Because Burn's GPU backend types (`Wgpu`/`Fusion`) are not `Send`, the model
//! lives exclusively on a dedicated inference thread. Axum handlers communicate
//! with it via a `tokio::sync::mpsc` channel + per-request `oneshot` channel.
//!
//! ## Endpoints
//!
//! - `GET  /health`           — Liveness probe
//! - `GET  /ready`            — Readiness probe
//! - `GET  /v1/models`        — List loaded model
//! - `GET  /metrics`          — Prometheus text: requests, in-flight, latency,
//!   time to first token, prompt/completion tokens, prefill/decode time, stop reasons
//! - `POST /v1/generate`      — Legacy single-prompt generation
//! - `POST /v1/completions`   — OpenAI-compatible completions endpoint
//! - `POST /v1/chat/completions` — OpenAI-chat-shaped adapter (Task B2, MENS
//!   end-to-end completion): flattens `messages[]`/`tools[]` onto the same
//!   `do_generate` pipeline as the routes above and re-wraps the result into
//!   `choices[].message`, including `tool_calls` when the model's reply is a
//!   schema-valid, offered-tool-naming JSON object.
//! - `"stream": true` on the generation and chat routes answers with OpenAI-style
//!   SSE chunks ending in `data: [DONE]` (see `stream.rs`).
//! - `POST /v1/embeddings` — OpenAI-compatible embeddings endpoint (`HARN-04`):
//!   defaults to `hub.embedder` from `mens/config/domain-profiles.yaml`
//!   (`Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3`).

mod config;
#[cfg(feature = "execution-api")]
mod handlers;
#[cfg(feature = "execution-api")]
mod metrics;
mod prompt;
mod schema;
#[cfg(feature = "execution-api")]
mod stream;
mod worker;

pub use config::ServeConfig;
#[cfg(feature = "execution-api")]
#[allow(unused_imports)]
pub use prompt::validate_structured_output;
#[cfg(feature = "execution-api")]
#[allow(unused_imports)]
pub use schema::{
    ChatCompletionRequest, ChatCompletionResponse, EmbeddingsInput, EmbeddingsRequest,
    EmbeddingsResponse, GenerateRequest, GenerateResponse,
};

use anyhow::Result;
#[cfg(feature = "execution-api")]
use std::collections::HashMap;
#[cfg(feature = "execution-api")]
use vox_populi::mens::tensor::{
    size_select::{self, Selection},
    spoke_base_resolver::TrainBase,
};

/// Run the inference server using Axum (`execution-api` feature).
///
/// With default features this is unused (serve subcommands are `cfg` gated); keep it for
/// `cargo build --features execution-api` and for unit tests below.
#[cfg_attr(not(feature = "execution-api"), allow(dead_code))]
pub fn run_serve(config: &ServeConfig) -> Result<()> {
    use owo_colors::OwoColorize;

    eprintln!("{}", "╔══════════════════════════════════════════╗".cyan());
    eprintln!("{}", "║   Vox Mens Inference Server            ║".cyan());
    eprintln!("{}", "╚══════════════════════════════════════════╝".cyan());
    eprintln!();

    if !config.model_path.exists() {
        anyhow::bail!(
            "Model checkpoint not found at {}.\n\
             Run `vox mens train` first to produce a checkpoint.",
            config.model_path.display()
        );
    }

    let model_size = if config.model_path.is_dir() {
        [
            "candle_qlora_adapter.safetensors",
            "merged.safetensors",
            "model.safetensors",
            "model.safetensors.index.json",
        ]
        .iter()
        .map(|f| config.model_path.join(f))
        .find(|p| p.is_file())
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or_else(|| {
            std::fs::metadata(&config.model_path)
                .map(|m| m.len())
                .unwrap_or(0)
        })
    } else {
        std::fs::metadata(&config.model_path)?.len()
    };
    eprintln!(
        "  Model:       {} ({:.1} MB)",
        config.model_path.display(),
        model_size as f64 / 1_048_576.0
    );
    eprintln!("  Host:        {}", config.host);
    eprintln!("  Port:        {}", config.port);
    eprintln!("  Max tokens:  {}", config.max_tokens);
    eprintln!("  Temperature: {}", config.temperature);
    eprintln!();

    run_serve_inner(config)
}

#[cfg_attr(not(feature = "execution-api"), allow(dead_code))]
fn resolve_serve_run_dir_for_path(model_path: &std::path::Path) -> &std::path::Path {
    if model_path.is_dir() {
        model_path
    } else {
        model_path.parent().unwrap_or(std::path::Path::new("."))
    }
}

#[cfg_attr(not(feature = "execution-api"), allow(dead_code))]
fn validate_serve_checkpoint(model_path: &std::path::Path) -> Result<&std::path::Path> {
    use vox_populi::mens::tensor::manifest::{
        ArchParams, CheckpointKind, validate_checkpoint_manifest,
    };

    let run_dir = resolve_serve_run_dir_for_path(model_path);
    let arch = ArchParams::from_manifest(run_dir)?;
    let kind = if run_dir.join("candle_qlora_adapter.safetensors").is_file() {
        Some(CheckpointKind::Lora)
    } else if run_dir.join("merged.safetensors").is_file() {
        Some(CheckpointKind::Merged)
    } else {
        None
    };
    validate_checkpoint_manifest(model_path, run_dir, arch.to_validate_params(kind))?;
    Ok(run_dir)
}

#[cfg_attr(not(feature = "execution-api"), allow(dead_code))]
fn derive_served_model_name(model_path: &std::path::Path) -> String {
    if model_path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        == Some("snapshots")
        && let Some(models_dir) = model_path
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
        && models_dir.starts_with("models--")
        && let Some(repo) = models_dir
            .strip_prefix("models--")
            .and_then(|rest| rest.split_once("--"))
            .map(|(_, r)| r)
        && !repo.is_empty()
    {
        return repo.to_ascii_lowercase();
    }
    if model_path.is_dir()
        && let Some(name) = model_path.file_name().and_then(|s| s.to_str())
        && !name.is_empty()
    {
        return name.to_string();
    }
    model_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("vox-ml-cli-model")
        .to_string()
}

#[cfg(feature = "execution-api")]
#[cfg_attr(not(feature = "execution-api"), allow(dead_code))]
fn run_serve_inner(config: &ServeConfig) -> Result<()> {
    use axum::Router;
    use axum::routing::{get, post};
    use std::sync::Arc;

    use owo_colors::OwoColorize;

    let run_dir = validate_serve_checkpoint(&config.model_path)?;

    let model_name = derive_served_model_name(&config.model_path);

    let system_prompt = config
        .system_prompt
        .clone()
        .unwrap_or_else(vox_corpus::training::generate_training_system_prompt);
    // One fresh reading right before the worker thread loads the model (D-05);
    // the run's base is an explicit size, judged by its floor_mb (D-07).
    let base = vox_populi::mens::tensor::manifest::load_manifest(run_dir)
        .ok()
        .flatten()
        .and_then(|m| m.base_model);
    let root = vox_corpus::training::contract::find_workspace_root();
    let overlay = size_select::load_ladder_overlay(root.as_deref())?;
    let free = size_select::read_free_memory();
    if let Some(note) = serve_fit_note(
        base.as_deref(),
        &overlay,
        free.as_ref(),
        crate::commands::schola::train::force_train_env(),
    )? {
        eprintln!("  size: {note}");
    }
    let (tx, ready) = worker::spawn_inference_worker(config, &model_name, &system_prompt);
    let embedder_model = handlers::resolve_hub_embedder(root.as_deref());
    let shutdown_notify = Arc::new(tokio::sync::Notify::new());

    let state = handlers::AppState {
        tx: Arc::new(std::sync::Mutex::new(Some(tx))),
        model_name: Arc::from(model_name.as_str()),
        embedder_model: Arc::from(embedder_model.as_str()),
        ready,
        shutdown_notify: shutdown_notify.clone(),
        metrics: Default::default(),
    };

    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/ready", get(handlers::ready))
        .route("/v1/models", get(handlers::list_models))
        .route("/metrics", get(handlers::metrics))
        .route("/v1/generate", post(stream::generate_route))
        .route("/generate", post(stream::generate_route))
        .route("/v1/completions", post(stream::generate_route))
        .route("/v1/chat/completions", post(stream::chat_route))
        .route("/v1/embeddings", post(handlers::do_embeddings))
        .route("/v1/admin/shutdown", post(handlers::admin_shutdown))
        .with_state(state);

    let addr = format!("{}:{}", config.host, config.port);
    eprintln!("  {} Listening on http://{}", "✓".green(), addr.cyan());
    eprintln!("  Press Ctrl-C to stop.");
    eprintln!();

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(async {
        let listener = tokio::net::TcpListener::bind(&addr)
            .await
            .map_err(|e| anyhow::anyhow!("Failed to bind {}: {}", addr, e))?;
        eprintln!("  {} Server ready", "✓".green());

        let shutdown_signal = async move {
            let ctrl_c = async {
                let _ = tokio::signal::ctrl_c().await;
            };

            #[cfg(unix)]
            let sigterm = async {
                use tokio::signal::unix::{SignalKind, signal};
                if let Ok(mut stream) = signal(SignalKind::terminate()) {
                    let _ = stream.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            };

            #[cfg(not(unix))]
            let sigterm = std::future::pending::<()>();

            let admin_notify = shutdown_notify.notified();

            tokio::select! {
                _ = ctrl_c => {
                    eprintln!("\nReceived Ctrl-C, shutting down gracefully...");
                }
                _ = sigterm => {
                    eprintln!("\nReceived SIGTERM, shutting down gracefully...");
                }
                _ = admin_notify => {
                    eprintln!("\nReceived admin shutdown request, shutting down gracefully...");
                }
            }
        };

        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(shutdown_signal)
        .await
        .map_err(|e| anyhow::anyhow!("Server error: {}", e))
    })
}

/// Stub when Axum stack is off — only reached from [`run_serve`], which is unused in default CLI builds.
#[cfg(not(feature = "execution-api"))]
#[allow(dead_code)]
fn run_serve_inner(config: &ServeConfig) -> Result<()> {
    use owo_colors::OwoColorize;
    eprintln!(
        "  {} Axum HTTP server requires the `execution-api` feature.",
        "⚠".yellow()
    );
    eprintln!("  Rebuild with: cargo build --features execution-api");
    eprintln!();
    eprintln!(
        "  Server would bind to http://{}:{}",
        config.host, config.port
    );
    eprintln!(
        "  Endpoints: GET /health, GET /ready, GET /v1/models, GET /metrics, POST /v1/completions, \
         POST /v1/chat/completions, POST /v1/embeddings"
    );
    Ok(())
}

/// Whether the run's recorded base still fits free memory. A base off the
/// ladder, or none recorded, has no floor to check (`Ok(None)`). `force` is
/// training's `VOX_MENS_FORCE_TRAIN` override (D-04); serve never steps the
/// run's explicit size down (D-05).
#[cfg(feature = "execution-api")]
fn serve_fit_note(
    base_model: Option<&str>,
    overlay: &HashMap<String, Vec<TrainBase>>,
    free: Option<&size_select::FreeMemory>,
    force: bool,
) -> Result<Option<String>> {
    let Some(base) = base_model else {
        return Ok(None);
    };
    // A name the ladder cannot resolve (`custom-base`) is not a size either.
    if size_select::resolve_base_pin(base, overlay).is_err() {
        return Ok(None);
    }
    match size_select::select_size(overlay, free, Some(base), force)? {
        Selection::Size(pick) => Ok(Some(pick.note)),
        Selection::PassThrough(_) => Ok(None),
    }
}

#[cfg(all(test, feature = "execution-api"))]
mod prompt_tests {
    use super::*;

    #[test]
    fn prompt_for_output_mode_wraps_strict_json() {
        let out = prompt::prompt_for_output_mode("hello", Some("strict_json"));
        assert!(out.contains("single valid JSON object"));
        assert!(out.contains("hello"));
        assert!(out.contains("No markdown fences"));
    }

    #[test]
    fn prompt_for_output_mode_passthrough_when_none() {
        let out = prompt::prompt_for_output_mode("hello", None);
        assert_eq!(out, "hello");
    }

    #[test]
    fn prompt_for_output_mode_passthrough_when_empty() {
        let out = prompt::prompt_for_output_mode("hello", Some(""));
        assert_eq!(out, "hello");
    }

    #[test]
    fn validate_structured_output_schema_accepts_valid() {
        // Matches `vox_corpus::corpus::structured_eval::validate_against_schema` flat key → type string form.
        let schema = serde_json::json!({"name": "string"});
        assert!(validate_structured_output(
            r#"{"name":"ok"}"#,
            Some("strict_json"),
            Some(&schema)
        ));
    }

    #[test]
    fn validate_structured_output_schema_rejects_invalid() {
        let schema = serde_json::json!({"name": "string"});
        assert!(!validate_structured_output(
            r#"{"other":1}"#,
            Some("strict_json"),
            Some(&schema)
        ));
    }

    #[test]
    fn is_valid_json_prefix_accepts_prefixes() {
        assert!(prompt::is_valid_json_prefix(""));
        assert!(prompt::is_valid_json_prefix("{"));
        assert!(prompt::is_valid_json_prefix(r#"{"a"#));
        assert!(prompt::is_valid_json_prefix(r#"{"a":1}"#));
    }

    #[test]
    fn validate_structured_output_jsonl_with_schema() {
        let schema = serde_json::json!({"x": "number"});
        assert!(validate_structured_output(
            r#"{"x":1}
{"x":2}"#,
            Some("jsonl_records"),
            Some(&schema)
        ));
        assert!(!validate_structured_output(
            r#"{"x":"not a number"}"#,
            Some("jsonl_records"),
            Some(&schema)
        ));
    }

    const PIN_8B: &str = "Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218";
    const FREE: size_select::FreeMemory = size_select::FreeMemory {
        mb: 13_000,
        source: "test",
    };

    fn overlay() -> HashMap<String, Vec<TrainBase>> {
        size_select::load_ladder_overlay(None).expect("embedded gpu-specs")
    }

    /// The ladder's QLoRA floor for `pin`, so these tests follow gpu-specs.yaml.
    fn qlora_floor(pin: &str) -> u32 {
        overlay()["qwen3_code"]
            .iter()
            .find(|b| b.hf_id == pin && b.methods.iter().any(|m| m == "qlora"))
            .unwrap_or_else(|| panic!("QLoRA rung {pin}"))
            .floor_mb
    }

    #[test]
    fn serve_fit_note_refuses_a_ladder_base_that_does_not_fit() {
        let base = "Qwen/Qwen3-32B@9216db5781bf21249d130ec9da846c4624c16137";
        let err = serve_fit_note(Some(base), &overlay(), Some(&FREE), false)
            .expect_err("32B does not fit 13000 MB")
            .to_string();
        for want in ["32B", &qlora_floor(base).to_string(), "refusing"] {
            assert!(err.contains(want), "{want} missing: {err}");
        }
    }

    /// WR-04: training's force override also lets serve load a base whose
    /// training floor does not fit (the floor overstates inference, D-07).
    #[test]
    fn serve_fit_note_forced_serves_a_base_that_does_not_fit() {
        let base = "Qwen/Qwen3-32B@9216db5781bf21249d130ec9da846c4624c16137";
        let note = serve_fit_note(Some(base), &overlay(), Some(&FREE), true)
            .expect("forced")
            .expect("a ladder base has a note");
        assert!(note.contains("32B") && note.contains("forced"), "{note}");
    }

    #[test]
    fn serve_fit_note_reports_a_ladder_base_that_fits() {
        let free = size_select::FreeMemory {
            mb: u64::from(qlora_floor(PIN_8B)),
            source: "test",
        };
        let note = serve_fit_note(Some(PIN_8B), &overlay(), Some(&free), false).expect("8B fits");
        assert!(note.is_some_and(|n| n.contains("8B")));
    }

    #[test]
    fn serve_fit_note_without_a_reading_keeps_an_explicit_base() {
        let note = serve_fit_note(Some(PIN_8B), &overlay(), None, false).expect("kept");
        assert!(note.is_some_and(|n| n.contains("fit not checked")));
    }

    #[test]
    fn serve_fit_note_passes_unknown_and_missing_bases() {
        let ov = overlay();
        assert!(
            serve_fit_note(None, &ov, Some(&FREE), false)
                .unwrap()
                .is_none()
        );
        for base in ["org/model", "/models/snapshots/qwen3", "custom-base"] {
            assert!(
                serve_fit_note(Some(base), &ov, Some(&FREE), false)
                    .unwrap()
                    .is_none(),
                "{base}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn serve_config_defaults() {
        let cfg = ServeConfig::default();
        assert_eq!(cfg.port, 11435);
        assert_eq!(cfg.max_tokens, 256);
        assert!((cfg.temperature - 0.7).abs() < 1e-6);
        assert_eq!(cfg.host, "127.0.0.1");
    }

    #[test]
    fn serve_fails_on_missing_model() {
        let cfg = ServeConfig {
            model_path: PathBuf::from("/nonexistent/path/model.bin"),
            ..Default::default()
        };
        let result = run_serve(&cfg);
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(
            msg.contains("not found"),
            "error should mention 'not found': {msg}"
        );
    }

    #[test]
    fn validate_serve_checkpoint_reads_manifest_from_directory_and_accepts_hf_base() {
        let tmp = tempfile::TempDir::new().expect("tempdir");

        // 1. Fine-tuned MENS run directory with non-default arch in training_manifest.json.
        let lora_dir = tmp.path().join("qwen3.5-2b");
        std::fs::create_dir_all(&lora_dir).unwrap();
        std::fs::write(
            lora_dir.join("candle_qlora_adapter.safetensors"),
            vec![0u8; 512],
        )
        .unwrap();
        std::fs::write(
            lora_dir.join("training_manifest.json"),
            r#"{"vocab_size":248320,"d_model":2048,"n_heads":16,"n_layers":24,"base_model":"Qwen/Qwen3.5-2B","tokenizer_path":null,"train_file":"train.jsonl","rank":16,"alpha":32.0,"seq_len":1024,"epochs":1,"run_id":null,"git_sha":null,"device_profile":null}"#,
        )
        .unwrap();
        let resolved = validate_serve_checkpoint(&lora_dir).expect("LoRA run dir must validate");
        assert_eq!(resolved, lora_dir.as_path());

        // 2. Raw HF base model directory with model.safetensors and no training_manifest.json.
        let hf_single = tmp.path().join("hf-single");
        std::fs::create_dir_all(&hf_single).unwrap();
        std::fs::write(hf_single.join("model.safetensors"), vec![0u8; 512]).unwrap();
        let resolved_single =
            validate_serve_checkpoint(&hf_single).expect("HF single safetensors dir must validate");
        assert_eq!(resolved_single, hf_single.as_path());

        // 3. Sharded HF base model directory with model.safetensors.index.json + shard.
        let hf_sharded = tmp.path().join("hf-sharded");
        std::fs::create_dir_all(&hf_sharded).unwrap();
        std::fs::write(
            hf_sharded.join("model.safetensors.index.json"),
            r#"{"weight_map":{"w":"model-00001-of-00001.safetensors"}}"#,
        )
        .unwrap();
        std::fs::write(
            hf_sharded.join("model-00001-of-00001.safetensors"),
            vec![0u8; 512],
        )
        .unwrap();
        let resolved_sharded =
            validate_serve_checkpoint(&hf_sharded).expect("HF sharded index dir must validate");
        assert_eq!(resolved_sharded, hf_sharded.as_path());
    }

    #[test]
    fn derive_served_model_name_preserves_dots_and_hf_repo_names() {
        let tmp = tempfile::TempDir::new().expect("tempdir");

        let run_dir = tmp.path().join("qwen3.5-2b");
        std::fs::create_dir_all(&run_dir).unwrap();
        assert_eq!(derive_served_model_name(&run_dir), "qwen3.5-2b");

        let hf_snap = tmp
            .path()
            .join("models--Qwen--Qwen3.5-0.8B")
            .join("snapshots")
            .join("2fc06364715b967f1860aea9cf38778875588b17");
        std::fs::create_dir_all(&hf_snap).unwrap();
        assert_eq!(derive_served_model_name(&hf_snap), "qwen3.5-0.8b");

        let hf_double_dash = tmp
            .path()
            .join("models--org--foo--bar")
            .join("snapshots")
            .join("rev1");
        std::fs::create_dir_all(&hf_double_dash).unwrap();
        assert_eq!(derive_served_model_name(&hf_double_dash), "foo--bar");
    }
}
