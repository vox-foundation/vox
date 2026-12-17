//! Inference worker thread. Owns the model; communicates via mpsc + oneshot.

#[cfg(feature = "execution-api")]
use super::config::ServeConfig;
#[cfg(feature = "execution-api")]
use anyhow::Result;
#[cfg(feature = "execution-api")]
#[cfg(feature = "execution-api")]
use std::sync::Arc;
#[cfg(feature = "execution-api")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(feature = "execution-api")]
use std::sync::mpsc::SyncSender;

/// Internal message sent from Axum handlers to the inference worker thread.
#[cfg(feature = "execution-api")]
#[allow(dead_code)]
pub struct InferenceRequest {
    pub prompt: String,
    pub max_tokens: usize,
    pub temperature: f32,
    pub seed: Option<u64>,
    pub top_p: Option<f32>,
    pub top_k: usize,
    pub output_mode: Option<String>,
    /// Per-request system prompt override (see `GenerateRequest::system_prompt`
    /// in `schema.rs`). When present and non-empty, REPLACES the worker's
    /// startup-default system prompt for this request; otherwise the
    /// startup default is used unchanged.
    pub system_prompt: Option<String>,
    /// Serving lane, resolved from `GenerateRequest::lane` by `do_generate`.
    /// Carried by value (it is `Copy`) so every repair retry of one request
    /// sends the same lane. The plugin picks the assistant-turn prefix from it.
    pub lane: vox_eval::qwen_reasoning::Lane,
    pub reply: tokio::sync::oneshot::Sender<Result<Generation, String>>,
    /// When set, each decoded piece is sent here as it is sampled. A closed
    /// receiver (client went away) stops generation early.
    pub tokens: Option<tokio::sync::mpsc::UnboundedSender<String>>,
}

/// One finished generation: the text plus the backend's timing/usage JSON
/// (`prompt_tokens`, `completion_tokens`, `prefill_ms`, `decode_ms`, `stop_reason`, ...).
#[cfg(feature = "execution-api")]
#[derive(Debug, Clone, Default)]
pub struct Generation {
    pub text: String,
    pub stats: serde_json::Value,
}

#[cfg(feature = "execution-api")]
impl Generation {
    /// A generation with no backend stats (test fakes).
    #[cfg(test)]
    pub fn from_text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            stats: serde_json::Value::Null,
        }
    }

    /// Parse a backend result JSON (`{"generated_text": ..., <stats>}`).
    pub fn parse(resp: &str) -> Result<Self, String> {
        let stats: serde_json::Value = serde_json::from_str(resp).map_err(|e| e.to_string())?;
        let text = stats
            .get("generated_text")
            .and_then(|t| t.as_str())
            .unwrap_or_default()
            .to_string();
        Ok(Self { text, stats })
    }

    /// A request skipped before it ran.
    pub fn cancelled() -> Self {
        Self {
            text: String::new(),
            stats: serde_json::json!({ "stop_reason": "cancelled" }),
        }
    }

    pub fn stat_u64(&self, key: &str) -> Option<u64> {
        self.stats.get(key).and_then(|v| v.as_u64())
    }

    pub fn stop_reason(&self) -> Option<&str> {
        self.stats.get("stop_reason").and_then(|v| v.as_str())
    }

    /// OpenAI `finish_reason` for this generation.
    pub fn finish_reason(&self) -> &'static str {
        match self.stop_reason() {
            Some("max_tokens") => "length",
            _ => "stop",
        }
    }
}

/// True when a streaming request's client has gone: its token receiver is dropped.
#[cfg(feature = "execution-api")]
pub(crate) fn skip_closed(tokens: &Option<tokio::sync::mpsc::UnboundedSender<String>>) -> bool {
    tokens.as_ref().is_some_and(|t| t.is_closed())
}

/// Hand a dequeued request back to run, or answer it `cancelled` (not an error,
/// so it is counted under `stop_cancelled`) when nobody waits for it any more.
#[cfg(feature = "execution-api")]
pub(crate) fn skip_if_closed(req: InferenceRequest) -> Option<InferenceRequest> {
    if !skip_closed(&req.tokens) {
        return Some(req);
    }
    let _ = req.reply.send(Ok(Generation::cancelled()));
    None
}

/// Spawn the inference worker thread and return the channel sender.
///
/// Wires into the host-selected Candle plugin via `MlBackend::run_inference`, which
/// loads the model directory (expects tokenizer.json, candle_qlora_adapter.safetensors /
/// merged.safetensors, adapter_manifest.json, config.json) on the first request and
/// generates from the plugin's `InferenceEngine::generate`. The plugin reloads the engine
/// on each call (stateless), so no model object is retained across requests.
#[cfg(feature = "execution-api")]
pub fn spawn_inference_worker(
    config: &ServeConfig,
    model_name: &str,
    system_prompt: &str,
) -> (SyncSender<InferenceRequest>, Arc<AtomicBool>) {
    let model_path = config.model_path.to_string_lossy().to_string();
    let _ = model_name;
    let system_prompt = system_prompt.to_string();
    let ready = Arc::new(AtomicBool::new(false));
    let ready_for_worker = Arc::clone(&ready);

    let (tx, rx) = std::sync::mpsc::sync_channel::<InferenceRequest>(8);
    std::thread::spawn(move || {
        let ready = ready_for_worker;
        // Load the plugin once; keep it alive for the worker's lifetime.
        let plugin_id = vox_populi::mens::select_mens_backend(
            vox_populi::mens::DeviceKind::Best,
            &vox_plugin_host::probe(),
        );
        let plugin_result = vox_plugin_host::cached_code_plugin(plugin_id);
        let plugin = match plugin_result {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("{plugin_id} plugin not found: {e}");
                ready.store(false, Ordering::SeqCst);
                while let Ok(req) = rx.recv() {
                    let _ = req
                        .reply
                        .send(Err(format!("{plugin_id} plugin unavailable: {e}")));
                }
                return;
            }
        };
        let backend = match plugin.plugin.as_ml_backend().into_option() {
            Some(b) => b,
            None => {
                tracing::error!("{plugin_id} plugin has no MlBackend");
                ready.store(false, Ordering::SeqCst);
                while let Ok(req) = rx.recv() {
                    let _ = req.reply.send(Err(format!("{plugin_id} has no MlBackend")));
                }
                return;
            }
        };
        let handle = match backend.load_model(model_path.as_str().into()).into_result() {
            Ok(h) => h,
            Err(e) => {
                tracing::error!("load_model({model_path}): {e}");
                ready.store(false, Ordering::SeqCst);
                while let Ok(req) = rx.recv() {
                    let _ = req.reply.send(Err(format!("load_model failed: {e}")));
                }
                return;
            }
        };
        ready.store(true, Ordering::SeqCst);

        tracing::info!("Inference worker ready — model: {model_path}");
        while let Ok(req) = rx.recv() {
            let Some(req) = skip_if_closed(req) else {
                continue;
            };
            let prompt_json = inference_payload(&system_prompt, &req);
            let raw = match req.tokens.as_ref() {
                Some(tokens) => vox_plugin_host::ml_stream::run_inference_streaming(
                    &backend,
                    &handle,
                    &prompt_json,
                    &mut |piece| tokens.send(piece.to_string()).is_ok(),
                ),
                None => backend
                    .run_inference(&handle, prompt_json.as_str().into())
                    .into_result()
                    .map(|s| s.into_string())
                    .map_err(|e| e.to_string()),
            };
            let _ = req
                .reply
                .send(raw.and_then(|resp| Generation::parse(&resp)));
        }

        drop(handle);
    });
    (tx, ready)
}

/// Build the JSON payload sent to the ML backend's `run_inference`, carrying the
/// system prompt and the sampling parameters the request specified.
///
/// Precedence: a non-empty `req.system_prompt` (the caller's per-request
/// override) REPLACES `default_system_prompt` (the server's startup-baked
/// default) entirely — never stacked with it. An absent or empty
/// `req.system_prompt` falls back to `default_system_prompt` unchanged.
#[cfg(feature = "execution-api")]
pub(crate) fn inference_payload(default_system_prompt: &str, req: &InferenceRequest) -> String {
    let system_prompt = req
        .system_prompt
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(default_system_prompt);
    serde_json::json!({
        "system": system_prompt,
        "prompt": req.prompt,
        "max_tokens": req.max_tokens,
        "temperature": req.temperature,
        "top_k": req.top_k,
        "seed": req.seed,
        "top_p": req.top_p,
        "output_mode": req.output_mode,
        "lane": req.lane.as_str(),
    })
    .to_string()
}

#[cfg(all(test, feature = "execution-api"))]
mod tests {
    use super::{Generation, InferenceRequest, inference_payload, skip_closed, skip_if_closed};
    use crate::commands::ai::serve::metrics::ServeMetrics;
    use vox_eval::qwen_reasoning::Lane;

    #[test]
    fn the_payload_carries_the_system_prompt_and_the_sampling_parameters() {
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let req = InferenceRequest {
            prompt: "hi".into(),
            max_tokens: 8,
            temperature: 0.0,
            seed: None,
            top_p: None,
            top_k: 40,
            output_mode: Some("strict_json".into()),
            system_prompt: None,
            lane: Lane::Codegen,
            reply: tx,
            tokens: None,
        };
        let v: serde_json::Value =
            serde_json::from_str(&inference_payload("YOU ARE VOX", &req)).unwrap();
        assert_eq!(
            v["system"], "YOU ARE VOX",
            "the trained prompt format must reach the model"
        );
        assert_eq!(v["top_k"], 40);
        assert_eq!(
            v["output_mode"], "strict_json",
            "the JSON repair loop retries a model that was never asked for JSON"
        );
    }

    #[test]
    fn the_payload_carries_seed_and_top_p() {
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let mut req = InferenceRequest {
            prompt: "hi".into(),
            max_tokens: 8,
            temperature: 0.0,
            seed: Some(9),
            top_p: Some(0.5),
            top_k: 40,
            output_mode: None,
            system_prompt: None,
            lane: Lane::Codegen,
            reply: tx,
            tokens: None,
        };
        let v: serde_json::Value = serde_json::from_str(&inference_payload("S", &req)).unwrap();
        assert_eq!(v["seed"], 9);
        assert_eq!(v["top_p"], 0.5);
        req.seed = None;
        req.top_p = None;
        let v: serde_json::Value = serde_json::from_str(&inference_payload("S", &req)).unwrap();
        assert!(v["seed"].is_null() && v["top_p"].is_null());
    }

    /// (a) A non-empty per-request `system_prompt` REPLACES the server's
    /// startup default entirely — the default text must not appear anywhere
    /// in the payload sent to the worker.
    #[test]
    fn per_request_system_prompt_replaces_the_startup_default() {
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let req = InferenceRequest {
            prompt: "hi".into(),
            max_tokens: 8,
            temperature: 0.0,
            seed: None,
            top_p: None,
            top_k: 40,
            output_mode: None,
            system_prompt: Some("CALLER OVERRIDE".into()),
            lane: Lane::Codegen,
            reply: tx,
            tokens: None,
        };
        let v: serde_json::Value =
            serde_json::from_str(&inference_payload("STARTUP DEFAULT", &req)).unwrap();
        assert_eq!(v["system"], "CALLER OVERRIDE");
        assert_ne!(
            v["system"].as_str().unwrap(),
            "STARTUP DEFAULT",
            "override must replace, never append alongside, the startup default"
        );
        assert!(
            !v["system"].as_str().unwrap().contains("STARTUP DEFAULT"),
            "the startup default text must not leak into an overridden payload"
        );
    }

    /// (b) An absent per-request `system_prompt` falls back to the server's
    /// startup default, unchanged.
    #[test]
    fn absent_system_prompt_falls_back_to_startup_default() {
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let req = InferenceRequest {
            prompt: "hi".into(),
            max_tokens: 8,
            temperature: 0.0,
            seed: None,
            top_p: None,
            top_k: 40,
            output_mode: None,
            system_prompt: None,
            lane: Lane::Codegen,
            reply: tx,
            tokens: None,
        };
        let v: serde_json::Value =
            serde_json::from_str(&inference_payload("STARTUP DEFAULT", &req)).unwrap();
        assert_eq!(v["system"], "STARTUP DEFAULT");
    }

    /// (b) An empty-string per-request `system_prompt` (as opposed to
    /// absent) also falls back to the startup default — empty is treated as
    /// "no override", not as "override with nothing".
    #[test]
    fn empty_system_prompt_falls_back_to_startup_default() {
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let req = InferenceRequest {
            prompt: "hi".into(),
            max_tokens: 8,
            temperature: 0.0,
            seed: None,
            top_p: None,
            top_k: 40,
            output_mode: None,
            system_prompt: Some(String::new()),
            lane: Lane::Codegen,
            reply: tx,
            tokens: None,
        };
        let v: serde_json::Value =
            serde_json::from_str(&inference_payload("STARTUP DEFAULT", &req)).unwrap();
        assert_eq!(v["system"], "STARTUP DEFAULT");
    }

    #[test]
    fn the_payload_carries_the_lane() {
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let mut req = InferenceRequest {
            prompt: "hi".into(),
            max_tokens: 8,
            temperature: 0.0,
            seed: None,
            top_p: None,
            top_k: 40,
            output_mode: None,
            system_prompt: None,
            lane: Lane::Hub,
            reply: tx,
            tokens: None,
        };
        let v: serde_json::Value = serde_json::from_str(&inference_payload("S", &req)).unwrap();
        assert_eq!(v["lane"], "hub");
        req.lane = Lane::Codegen;
        let v: serde_json::Value = serde_json::from_str(&inference_payload("S", &req)).unwrap();
        assert_eq!(v["lane"], "codegen");
    }

    fn request_with(
        tokens: Option<tokio::sync::mpsc::UnboundedSender<String>>,
    ) -> (
        InferenceRequest,
        tokio::sync::oneshot::Receiver<Result<Generation, String>>,
    ) {
        let (reply, rx) = tokio::sync::oneshot::channel();
        let req = InferenceRequest {
            prompt: "hi".into(),
            max_tokens: 8,
            temperature: 0.0,
            seed: None,
            top_p: None,
            top_k: 40,
            output_mode: None,
            system_prompt: None,
            lane: Lane::Codegen,
            reply,
            tokens,
        };
        (req, rx)
    }

    #[test]
    fn skip_closed_is_true_only_for_a_sender_whose_receiver_is_gone() {
        assert!(
            !skip_closed(&None),
            "a non-streaming request is never skipped"
        );
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        assert!(
            !skip_closed(&Some(tx.clone())),
            "a live receiver is waited for"
        );
        drop(rx);
        assert!(
            skip_closed(&Some(tx)),
            "a dropped receiver means nobody waits"
        );
    }

    #[test]
    fn a_cancelled_generation_is_counted_under_stop_cancelled() {
        let g = Generation::cancelled();
        assert_eq!(g.stop_reason(), Some("cancelled"));
        let m = ServeMetrics::default();
        m.record_generation(&g);
        assert!(
            m.render("m").contains("reason=\"cancelled\"} 1"),
            "{}",
            m.render("m")
        );
    }

    #[test]
    fn a_queued_request_nobody_waits_for_is_answered_cancelled_and_not_run() {
        let (tok_tx, tok_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let (req, mut reply) = request_with(Some(tok_tx));
        drop(tok_rx);
        assert!(
            skip_if_closed(req).is_none(),
            "a closed request must not run"
        );
        let g = reply
            .try_recv()
            .expect("a reply")
            .expect("cancelled, not an error");
        assert_eq!(g.stop_reason(), Some("cancelled"));
    }

    #[test]
    fn a_queued_request_with_a_live_client_is_handed_back_untouched() {
        let (tok_tx, _tok_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let (req, mut reply) = request_with(Some(tok_tx));
        assert!(skip_if_closed(req).is_some());
        assert!(
            reply.try_recv().is_err(),
            "no reply is sent for a request that runs"
        );
        let (req, _reply) = request_with(None);
        assert!(skip_if_closed(req).is_some());
    }
}
