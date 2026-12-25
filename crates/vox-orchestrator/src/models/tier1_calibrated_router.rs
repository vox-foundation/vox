//! Tier-1 calibrated intent router (Platt scaling + OOS abstention) and edge backbone selection.

use serde::{Deserialize, Serialize};

/// Default confidence threshold below which Tier-1 routing abstains as out-of-scope.
pub const DEFAULT_TIER1_ABSTAIN_THRESHOLD: f64 = 0.30;

/// Logistic (Platt) probability calibrator mapping a raw logit/score `s` to `sigmoid(a * s + b)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlattCalibrator {
    pub a: f64,
    pub b: f64,
}

impl Default for PlattCalibrator {
    fn default() -> Self {
        Self { a: 1.0, b: 0.0 }
    }
}

#[inline]
fn sigmoid(z: f64) -> f64 {
    if z >= 0.0 {
        1.0 / (1.0 + (-z).exp())
    } else {
        let ez = z.exp();
        ez / (1.0 + ez)
    }
}

impl PlattCalibrator {
    /// Fallible variant of [`Self::fit`] that rejects empty or non-finite inputs explicitly.
    pub fn try_fit(samples: &[(f64, bool)]) -> Result<Self, String> {
        if samples.is_empty() {
            return Err("PlattCalibrator::try_fit requires at least one sample".to_string());
        }
        if samples.iter().any(|(x, _)| !x.is_finite()) {
            return Err("PlattCalibrator::try_fit rejected non-finite sample score".to_string());
        }
        Ok(Self::fit_checked(samples))
    }

    /// Fit `(a, b)` deterministically on `(raw_score, is_in_scope)` pairs using damped
    /// Newton-Raphson with Platt target smoothing and L2 stabilization.
    ///
    /// Rejects non-finite sample scores by returning [`Self::default()`].
    #[must_use]
    pub fn fit(samples: &[(f64, bool)]) -> Self {
        if samples.is_empty() || samples.iter().any(|(x, _)| !x.is_finite()) {
            return Self::default();
        }
        Self::fit_checked(samples)
    }

    fn fit_checked(samples: &[(f64, bool)]) -> Self {
        let n_pos = samples.iter().filter(|(_, y)| *y).count() as f64;
        let n_neg = samples.iter().filter(|(_, y)| !*y).count() as f64;
        let t_pos = (n_pos + 1.0) / (n_pos + 2.0);
        let t_neg = 1.0 / (n_neg + 2.0);

        let mut a = 0.0_f64;
        let mut b = ((n_pos + 1.0) / (n_neg + 1.0)).ln();
        let l2 = 1e-6_f64;

        let loss = |a_val: f64, b_val: f64| -> f64 {
            let mut sum = 0.5 * l2 * (a_val * a_val + b_val * b_val);
            for &(x, y) in samples {
                let t = if y { t_pos } else { t_neg };
                let z = a_val * x + b_val;
                // Stable log(1 + exp(z)) - t * z
                let softplus = if z >= 0.0 {
                    z + (-z).exp().ln_1p()
                } else {
                    z.exp().ln_1p()
                };
                sum += softplus - t * z;
            }
            sum
        };

        let mut cur_loss = loss(a, b);
        for _ in 0..100 {
            let mut g_a = l2 * a;
            let mut g_b = l2 * b;
            let mut h_aa = l2;
            let mut h_ab = 0.0_f64;
            let mut h_bb = l2;

            for &(x, y) in samples {
                let t = if y { t_pos } else { t_neg };
                let p = sigmoid(a * x + b);
                let diff = p - t;
                let w = (p * (1.0 - p)).max(1e-12);
                g_a += diff * x;
                g_b += diff;
                h_aa += w * x * x;
                h_ab += w * x;
                h_bb += w;
            }

            if g_a.abs() < 1e-7 && g_b.abs() < 1e-7 {
                break;
            }

            let det = h_aa * h_bb - h_ab * h_ab;
            if !det.is_finite() || det.abs() < 1e-15 {
                break;
            }

            let da = -(h_bb * g_a - h_ab * g_b) / det;
            let db = -(-h_ab * g_a + h_aa * g_b) / det;
            let dir_deriv = g_a * da + g_b * db;
            if !da.is_finite() || !db.is_finite() || !dir_deriv.is_finite() {
                break;
            }

            let mut step = 1.0_f64;
            let mut accepted = false;
            for _ in 0..30 {
                let next_a = a + step * da;
                let next_b = b + step * db;
                let next_loss = loss(next_a, next_b);
                if next_a.is_finite()
                    && next_b.is_finite()
                    && next_loss.is_finite()
                    && next_loss <= cur_loss + 1e-4 * step * dir_deriv
                {
                    a = next_a;
                    b = next_b;
                    cur_loss = next_loss;
                    accepted = true;
                    break;
                }
                step *= 0.5;
            }
            if !accepted {
                break;
            }
        }

        Self { a, b }
    }

    /// Predict calibrated probability `P(in_scope | raw_score)`.
    ///
    /// Returns `0.0` (safe abstain) for `NaN` inputs or non-finite parameters, and saturates
    /// `+/-inf` scores cleanly to `0.0` / `1.0` without `0.0 * inf = NaN`.
    #[must_use]
    pub fn predict_prob(&self, raw_score: f64) -> f64 {
        if !self.a.is_finite() || !self.b.is_finite() || raw_score.is_nan() {
            return 0.0;
        }
        if raw_score.is_infinite() {
            if self.a == 0.0 {
                return sigmoid(self.b).clamp(0.0, 1.0);
            }
            let positive_logit = (raw_score.is_sign_positive() && self.a > 0.0)
                || (raw_score.is_sign_negative() && self.a < 0.0);
            return if positive_logit { 1.0 } else { 0.0 };
        }
        let p = sigmoid(self.a * raw_score + self.b);
        if p.is_finite() {
            p.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Compute Expected Calibration Error (ECE) over `bins` (clamped to `1..=1024`) equal-width buckets in `[0.0, 1.0]`.
    ///
    /// Returns `f64::NAN` if any input probability is non-finite (`NaN` or `+/-inf`).
    #[must_use]
    pub fn expected_calibration_error(probs_and_labels: &[(f64, bool)], bins: usize) -> f64 {
        if probs_and_labels.is_empty() || bins == 0 {
            return 0.0;
        }
        if probs_and_labels.iter().any(|(p, _)| !p.is_finite()) {
            return f64::NAN;
        }
        let bins = bins.clamp(1, 1024);
        let mut sum_prob = vec![0.0_f64; bins];
        let mut sum_pos = vec![0.0_f64; bins];

        for &(raw_p, label) in probs_and_labels {
            let p = raw_p.clamp(0.0, 1.0);
            let mut idx = (p * bins as f64).floor() as usize;
            if idx >= bins {
                idx = bins - 1;
            }
            sum_prob[idx] += p;
            if label {
                sum_pos[idx] += 1.0;
            }
        }

        let n = probs_and_labels.len() as f64;
        sum_prob
            .iter()
            .zip(sum_pos.iter())
            .map(|(sp, sp_pos)| (sp_pos - sp).abs() / n)
            .sum()
    }
}

/// Free-function alias for [`PlattCalibrator::expected_calibration_error`].
#[must_use]
pub fn expected_calibration_error(probs_and_labels: &[(f64, bool)], bins: usize) -> f64 {
    PlattCalibrator::expected_calibration_error(probs_and_labels, bins)
}

/// Decision emitted by the calibrated Tier-1 intent router.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Tier1RouterDecision {
    InScope {
        intent_label: String,
        calibrated_prob: f64,
        category: crate::types::TaskCategory,
    },
    OutOfScopeAbstain {
        calibrated_prob: f64,
        reason: String,
    },
}

impl Tier1RouterDecision {
    /// Route an intent candidate using `calibrator` and `threshold` (default [`DEFAULT_TIER1_ABSTAIN_THRESHOLD`] = `0.30`).
    #[must_use]
    pub fn route_with_threshold(
        intent_label: &str,
        category: crate::types::TaskCategory,
        raw_score: f64,
        calibrator: &PlattCalibrator,
        threshold: f64,
    ) -> Self {
        route_with_threshold(intent_label, category, raw_score, calibrator, threshold)
    }
}

/// Calibrate `raw_score` and route either [`Tier1RouterDecision::InScope`] or [`Tier1RouterDecision::OutOfScopeAbstain`].
#[must_use]
pub fn route_with_threshold(
    intent_label: &str,
    category: crate::types::TaskCategory,
    raw_score: f64,
    calibrator: &PlattCalibrator,
    threshold: f64,
) -> Tier1RouterDecision {
    let calibrated_prob = calibrator.predict_prob(raw_score);
    if calibrated_prob >= threshold {
        Tier1RouterDecision::InScope {
            intent_label: intent_label.to_string(),
            calibrated_prob,
            category,
        }
    } else {
        Tier1RouterDecision::OutOfScopeAbstain {
            calibrated_prob,
            reason: format!(
                "calibrated probability {calibrated_prob:.4} below threshold {threshold:.4} for intent `{intent_label}`"
            ),
        }
    }
}

/// Target execution backbone for edge offload candidates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeBackboneTarget {
    Lfm3_1_7bQ4_0,
    AppleSystemLanguageModel3B,
    StandardLadder,
}

/// Workload category evaluated for edge backbone offload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OffloadTaskKind {
    ProseSummary,
    UiFormatting,
    LongLogTriage,
    CodeSynthesis,
}

/// Select the edge backbone target for a given context budget, memory ceiling, host OS/arch, and task kind.
#[must_use]
pub fn select_edge_backbone(
    context_tokens: usize,
    usable_ai_mem_mib: u64,
    is_macos_arm64: bool,
    task: OffloadTaskKind,
    offline: bool,
) -> EdgeBackboneTarget {
    let _ = offline;
    match task {
        OffloadTaskKind::LongLogTriage
            if context_tokens >= 16_384 && usable_ai_mem_mib <= 16_384 =>
        {
            EdgeBackboneTarget::Lfm3_1_7bQ4_0
        }
        OffloadTaskKind::ProseSummary | OffloadTaskKind::UiFormatting if is_macos_arm64 => {
            EdgeBackboneTarget::AppleSystemLanguageModel3B
        }
        _ => EdgeBackboneTarget::StandardLadder,
    }
}

/// Produces the raw (pre-calibration) in-scope score for a prompt against a task category.
///
/// Production backends embed the prompt (Qwen3-Embedding-0.6B / GLiNER2.5-Decide) and return a
/// similarity logit; install one with [`install_tier1_router`].
pub trait Tier1Encoder: Send + Sync {
    fn raw_score(&self, prompt: &str, task: crate::types::TaskCategory) -> f64;
}

/// Deterministic no-weights fallback: content-token count minus two, so contentless prompts
/// (empty / one word) land below the abstain threshold. ponytail: lexical only; swap in
/// [`EmbeddingTier1Encoder`] once the operator has weights.
pub struct LexicalTier1Encoder;

impl Tier1Encoder for LexicalTier1Encoder {
    fn raw_score(&self, prompt: &str, _task: crate::types::TaskCategory) -> f64 {
        let n = prompt
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 2)
            .count();
        n.min(16) as f64 - 2.0
    }
}

/// Embedding-backed encoder: cosine(embed(prompt), embed(task name)). `embed` is supplied by the
/// operator's backend (e.g. `vox-scientia` embedder) and returns `None` on failure (score `-4`).
pub struct EmbeddingTier1Encoder<F: Fn(&str) -> Option<Vec<f32>> + Send + Sync>(pub F);

impl<F: Fn(&str) -> Option<Vec<f32>> + Send + Sync> Tier1Encoder for EmbeddingTier1Encoder<F> {
    fn raw_score(&self, prompt: &str, task: crate::types::TaskCategory) -> f64 {
        let (Some(a), Some(b)) = ((self.0)(prompt), (self.0)(&task.to_string())) else {
            return -4.0;
        };
        let dot: f64 = a
            .iter()
            .zip(&b)
            .map(|(x, y)| f64::from(*x) * f64::from(*y))
            .sum();
        let n = |v: &[f32]| v.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt();
        let d = n(&a) * n(&b);
        if d == 0.0 { -4.0 } else { dot / d }
    }
}

/// Installed Tier-1 stack: encoder + Platt calibrator (fit on held-out data) + abstain threshold.
pub struct Tier1Router {
    pub encoder: Box<dyn Tier1Encoder>,
    pub calibrator: PlattCalibrator,
    pub threshold: f64,
}

static TIER1_ROUTER: std::sync::OnceLock<Tier1Router> = std::sync::OnceLock::new();

/// Install the production Tier-1 stack once at daemon start; returns false if already set.
pub fn install_tier1_router(router: Tier1Router) -> bool {
    TIER1_ROUTER.set(router).is_ok()
}

/// Backend chosen by [`install_default_tier1_router`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier1Backend {
    Lexical,
    Embedding,
    /// A router was already installed; nothing changed.
    AlreadyInstalled,
}

/// Startup entry point (called from `Orchestrator::new`): installs the embedding encoder when the
/// operator supplies an `embed` fn (Qwen3-Embedding-0.6B weights loaded), else the lexical fallback.
/// Operator wiring for weights: call this once with `Some(Box::new(|text| ...))` before the first
/// `Orchestrator::new`.
pub fn install_default_tier1_router(
    embed: Option<Box<dyn Fn(&str) -> Option<Vec<f32>> + Send + Sync>>,
) -> Tier1Backend {
    let (encoder, backend): (Box<dyn Tier1Encoder>, Tier1Backend) = match embed {
        Some(f) => (Box::new(EmbeddingTier1Encoder(f)), Tier1Backend::Embedding),
        None => (Box::new(LexicalTier1Encoder), Tier1Backend::Lexical),
    };
    if install_tier1_router(Tier1Router {
        encoder,
        calibrator: PlattCalibrator::default(),
        threshold: DEFAULT_TIER1_ABSTAIN_THRESHOLD,
    }) {
        backend
    } else {
        Tier1Backend::AlreadyInstalled
    }
}

/// Config surface: `VOX_TIER1_EMBED_URL` = OpenAI-compatible embeddings endpoint (e.g. a local
/// server for Qwen3-Embedding-0.6B; `/v1/embeddings` is appended when the path is bare),
/// `VOX_TIER1_EMBED_MODEL` = optional model name sent in the request.
#[must_use]
pub fn embed_fn_from_url(
    url: &str,
    model: &str,
) -> Box<dyn Fn(&str) -> Option<Vec<f32>> + Send + Sync> {
    let url = url.trim().trim_end_matches('/');
    let url = if url.ends_with("/embeddings") {
        url.to_string()
    } else {
        format!("{url}/v1/embeddings")
    };
    let model = model.to_string();
    // ponytail: blocking call per score, no cache; add an LRU if embed latency shows in routing.
    Box::new(move |text| {
        let v =
            super::edge_http::post_json(&url, &serde_json::json!({"model": model, "input": text}))?;
        v["data"][0]["embedding"]
            .as_array()?
            .iter()
            .map(|x| x.as_f64().map(|f| f as f32))
            .collect()
    })
}

/// Reads `VOX_TIER1_EMBED_URL`; `Some(embed)` when set, so startup selects the embedding encoder.
#[must_use]
pub fn embed_fn_from_env() -> Option<Box<dyn Fn(&str) -> Option<Vec<f32>> + Send + Sync>> {
    let url = std::env::var("VOX_TIER1_EMBED_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())?;
    let model = std::env::var("VOX_TIER1_EMBED_MODEL").unwrap_or_default();
    Some(embed_fn_from_url(&url, &model))
}

/// True once a router (lexical or embedding) is installed.
#[must_use]
pub fn tier1_router_installed() -> bool {
    TIER1_ROUTER.get().is_some()
}

/// Calibrated Tier-1 decision for `prompt` as `task` (installed backend, else lexical fallback).
#[must_use]
pub fn tier1_decide(prompt: &str, task: crate::types::TaskCategory) -> Tier1RouterDecision {
    let fallback;
    let r = match TIER1_ROUTER.get() {
        Some(r) => r,
        None => {
            fallback = Tier1Router {
                encoder: Box::new(LexicalTier1Encoder),
                calibrator: PlattCalibrator::default(),
                threshold: DEFAULT_TIER1_ABSTAIN_THRESHOLD,
            };
            &fallback
        }
    };
    route_with_threshold(
        &task.to_string(),
        task,
        r.encoder.raw_score(prompt, task),
        &r.calibrator,
        r.threshold,
    )
}

/// Apply Tier-1 to a [`SelectionIntent`](super::select::SelectionIntent): out-of-scope abstention
/// escalates off the cheap tier (quality-first axes, complexity >= 7). Returns true if escalated.
pub fn apply_tier1_to_intent(intent: &mut super::select::SelectionIntent, prompt: &str) -> bool {
    if matches!(
        tier1_decide(prompt, intent.task),
        Tier1RouterDecision::OutOfScopeAbstain { .. }
    ) {
        intent.axes = super::select::SelectionAxes::QUALITY_FIRST;
        intent.complexity = intent.complexity.max(7);
        return true;
    }
    false
}

/// Tier-2 edge offload: pick the operator-registered local model id for this workload, if any.
///
/// Debugging prompts are long-log triage, Chat is prose/UI formatting; everything else stays on
/// the standard ladder. Operator registers the weights and sets `VOX_EDGE_LFM3_MODEL_ID`
/// (LFM3-1.7B Q4_0, 8-16 GB hosts) and/or `VOX_EDGE_APPLE_MODEL_ID` (macOS SystemLanguageModel).
#[must_use]
pub fn edge_offload_model_id(task: crate::types::TaskCategory, prompt: &str) -> Option<String> {
    use crate::types::TaskCategory as T;
    let kind = match task {
        T::Debugging => OffloadTaskKind::LongLogTriage,
        T::Chat => OffloadTaskKind::ProseSummary,
        _ => return None,
    };
    let mem_mib = crate::services::local_resources::snapshot()?.memory_free_mb;
    let var = match select_edge_backbone(
        prompt.len() / 4,
        mem_mib,
        cfg!(all(target_os = "macos", target_arch = "aarch64")),
        kind,
        false,
    ) {
        EdgeBackboneTarget::Lfm3_1_7bQ4_0 => "VOX_EDGE_LFM3_MODEL_ID",
        EdgeBackboneTarget::AppleSystemLanguageModel3B => "VOX_EDGE_APPLE_MODEL_ID",
        EdgeBackboneTarget::StandardLadder => return None,
    };
    let id = std::env::var(var).ok().filter(|s| !s.trim().is_empty());
    // A configured llama.cpp edge server stands in for an unregistered LFM3 model id.
    if id.is_none() && var == "VOX_EDGE_LFM3_MODEL_ID" && tier2_edge_url().is_some() {
        return Some(TIER2_EDGE_MODEL_ID.to_string());
    }
    id
}

/// Id of the synthetic Tier-2 edge model backed by `VOX_TIER2_EDGE_URL`.
pub const TIER2_EDGE_MODEL_ID: &str = "lfm3-1.7b-edge";

static TIER2_EDGE_URL: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// Startup hook (called from `Orchestrator::new`): latch `VOX_TIER2_EDGE_URL`, the base URL of a
/// local llama.cpp server (`llama-server -m LFM3-1.7B-Q4_0.gguf --port 8081`).
pub fn install_tier2_edge_from_env() -> Option<String> {
    TIER2_EDGE_URL
        .get_or_init(|| {
            std::env::var("VOX_TIER2_EDGE_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .clone()
}

#[must_use]
pub fn tier2_edge_url() -> Option<String> {
    TIER2_EDGE_URL.get().cloned().flatten()
}

/// llama.cpp `/health` reachability probe (operator diagnostics).
#[must_use]
pub fn tier2_edge_healthy(url: &str) -> bool {
    super::edge_http::request(
        "GET",
        &format!("{}/health", url.trim_end_matches('/')),
        None,
    )
    .is_some()
}

/// Registry-shaped spec for the edge server (`ProviderType::Custom` -> `/v1/chat/completions`).
#[must_use]
pub fn tier2_edge_spec(url: &str) -> super::spec::ModelSpec {
    use super::spec::*;
    ModelSpec {
        id: TIER2_EDGE_MODEL_ID.into(),
        canonical_slug: TIER2_EDGE_MODEL_ID.into(),
        provider: "llamacpp-edge".into(),
        provider_type: ProviderType::Custom(url.trim().to_string()),
        max_tokens: 4096,
        cost_per_1k: 0.0,
        cost_per_1k_input: 0.0,
        cost_per_1k_output: 0.0,
        is_free: true,
        observed_cost_per_1k: None,
        strengths: vec![crate::models::StrengthTag::Generalist],
        capabilities: ModelCapabilities::default(),
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        pricing_source: PricingSource::Bootstrap,
        supported_parameters: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::TaskCategory;

    #[test]
    fn embed_fn_talks_to_openai_compatible_server() {
        let url = super::super::edge_http::mock_server(vec![
            r#"{"data":[{"embedding":[1.0,0.0]}]}"#.into(),
            r#"{"data":[{"embedding":[1.0,0.0]}]}"#.into(),
        ]);
        let enc = EmbeddingTier1Encoder(embed_fn_from_url(&url, "qwen3-embedding-0.6b"));
        let s = enc.raw_score("fix the bug", TaskCategory::CodeGen);
        assert!((s - 1.0).abs() < 1e-9, "{s}");
        // Dead server -> sentinel (router then abstains), never a panic.
        let dead = EmbeddingTier1Encoder(embed_fn_from_url("http://127.0.0.1:9", ""));
        assert_eq!(dead.raw_score("x", TaskCategory::CodeGen), -4.0);
    }

    #[test]
    fn tier2_edge_spec_routes_to_chat_completions_and_probes_health() {
        let url = super::super::edge_http::mock_server(vec![r#"{"status":"ok"}"#.into()]);
        assert!(tier2_edge_healthy(&url));
        assert!(!tier2_edge_healthy("http://127.0.0.1:9"));
        let spec = tier2_edge_spec(&url);
        let cfg = crate::models::registry::llm_config_for_spec(&spec, TaskCategory::Debugging);
        assert_eq!(cfg.base_url.unwrap(), format!("{url}/v1/chat/completions"));
        assert_eq!(spec.id, TIER2_EDGE_MODEL_ID);
    }

    #[test]
    fn orchestrator_startup_installs_tier1_router_once() {
        let _orch = crate::Orchestrator::new(crate::config::OrchestratorConfig::for_testing());
        assert!(tier1_router_installed());
        // Idempotent: a second startup (or a late operator embedder) cannot replace it.
        assert_eq!(
            install_default_tier1_router(None),
            Tier1Backend::AlreadyInstalled
        );
        assert!(matches!(
            tier1_decide("a", TaskCategory::CodeGen),
            Tier1RouterDecision::OutOfScopeAbstain { .. }
        ));
    }

    #[test]
    fn tier1_fallback_abstains_on_contentless_prompt_and_escalates_intent() {
        let mut i = super::super::select::SelectionIntent::for_task(TaskCategory::CodeGen);
        i.complexity = 3;
        assert!(apply_tier1_to_intent(&mut i, "hm"));
        assert_eq!(i.complexity, 7);
        let mut j = super::super::select::SelectionIntent::for_task(TaskCategory::CodeGen);
        j.complexity = 3;
        assert!(!apply_tier1_to_intent(
            &mut j,
            "add a retry loop to the fetch helper"
        ));
        assert_eq!(j.complexity, 3);
    }

    #[test]
    fn embedding_encoder_scores_cosine() {
        let enc = EmbeddingTier1Encoder(|t: &str| Some(vec![t.len() as f32, 1.0]));
        let s = enc.raw_score("CodeGen", TaskCategory::CodeGen);
        assert!((s - 1.0).abs() < 1e-9, "{s}");
        let none = EmbeddingTier1Encoder(|_: &str| None);
        assert_eq!(none.raw_score("x", TaskCategory::CodeGen), -4.0);
    }

    #[test]
    fn platt_calibration_reduces_ece_from_above_018_to_below_006() {
        // Synthetic dataset where raw uncalibrated scores are mis-scaled & shifted logits:
        // true logit = 1.4 * x - 1.8, whereas uncalibrated raw probability uses sigmoid(x) directly.
        let mut raw_samples = Vec::new();
        let mut uncalibrated_pairs = Vec::new();
        for i in 0..400 {
            let x = -3.0 + 6.0 * (i as f64 / 399.0);
            let true_p = sigmoid(1.4 * x - 1.8);
            // Deterministic pseudo-binary label realization via stratified error accumulator
            let bucket_phase = ((i * 37) % 100) as f64 / 100.0;
            let label = bucket_phase < true_p;
            raw_samples.push((x, label));
            uncalibrated_pairs.push((sigmoid(x), label));
        }

        let uncalibrated_ece = PlattCalibrator::expected_calibration_error(&uncalibrated_pairs, 10);
        assert!(
            uncalibrated_ece > 0.18,
            "expected uncalibrated ECE > 0.18, got {uncalibrated_ece:.4}"
        );

        let calibrator = PlattCalibrator::fit(&raw_samples);
        let calibrated_pairs: Vec<(f64, bool)> = raw_samples
            .iter()
            .map(|&(x, label)| (calibrator.predict_prob(x), label))
            .collect();
        let calibrated_ece = PlattCalibrator::expected_calibration_error(&calibrated_pairs, 10);
        assert!(
            calibrated_ece < 0.06,
            "expected calibrated ECE < 0.06, got {calibrated_ece:.4}"
        );
    }

    #[test]
    fn calibrated_router_abstains_at_least_97_percent_on_synthetic_oos_scores() {
        // Fit calibrator on in-scope (>= +1.5) vs out-of-scope (<= -0.8) raw scores.
        let mut train = Vec::new();
        for i in 0..100 {
            let pos_score = 1.5 + (i as f64) * 0.03;
            let neg_score = -0.8 - (i as f64) * 0.03;
            train.push((pos_score, true));
            train.push((neg_score, false));
        }
        let calibrator = PlattCalibrator::fit(&train);

        // Synthetic OOS evaluation set (100 scores spanning the OOS distribution).
        let oos_scores: Vec<f64> = (0..100).map(|i| -0.9 - (i as f64) * 0.04).collect();
        let abstained = oos_scores
            .iter()
            .filter(|&&score| {
                matches!(
                    route_with_threshold(
                        "unknown.oos",
                        TaskCategory::General,
                        score,
                        &calibrator,
                        DEFAULT_TIER1_ABSTAIN_THRESHOLD,
                    ),
                    Tier1RouterDecision::OutOfScopeAbstain { .. }
                )
            })
            .count();
        let turn_away_rate = abstained as f64 / oos_scores.len() as f64;
        assert!(
            turn_away_rate >= 0.97,
            "expected >= 97% OOS turn-away rate, got {turn_away_rate:.4} ({abstained}/100)"
        );

        // Verify an in-scope score routes InScope.
        let in_scope = route_with_threshold(
            "code.refactor",
            TaskCategory::CodeGen,
            2.5,
            &calibrator,
            DEFAULT_TIER1_ABSTAIN_THRESHOLD,
        );
        match in_scope {
            Tier1RouterDecision::InScope {
                intent_label,
                calibrated_prob,
                category,
            } => {
                assert_eq!(intent_label, "code.refactor");
                assert!(calibrated_prob >= DEFAULT_TIER1_ABSTAIN_THRESHOLD);
                assert_eq!(category, TaskCategory::CodeGen);
            }
            other => panic!("expected InScope, got {other:?}"),
        }
    }

    #[test]
    fn edge_backbone_selection_rules() {
        assert_eq!(
            select_edge_backbone(16_384, 16_384, false, OffloadTaskKind::LongLogTriage, true,),
            EdgeBackboneTarget::Lfm3_1_7bQ4_0
        );
        assert_eq!(
            select_edge_backbone(16_383, 16_384, false, OffloadTaskKind::LongLogTriage, true,),
            EdgeBackboneTarget::StandardLadder
        );
        assert_eq!(
            select_edge_backbone(32_768, 32_768, false, OffloadTaskKind::LongLogTriage, true,),
            EdgeBackboneTarget::StandardLadder
        );
        assert_eq!(
            select_edge_backbone(4_096, 8_192, true, OffloadTaskKind::ProseSummary, false),
            EdgeBackboneTarget::AppleSystemLanguageModel3B
        );
        assert_eq!(
            select_edge_backbone(4_096, 8_192, true, OffloadTaskKind::UiFormatting, true),
            EdgeBackboneTarget::AppleSystemLanguageModel3B
        );
        assert_eq!(
            select_edge_backbone(4_096, 8_192, false, OffloadTaskKind::ProseSummary, true),
            EdgeBackboneTarget::StandardLadder
        );
        assert_eq!(
            select_edge_backbone(32_768, 8_192, true, OffloadTaskKind::CodeSynthesis, false),
            EdgeBackboneTarget::StandardLadder
        );
    }

    #[test]
    fn non_finite_inputs_and_extreme_bins_handled_safely() {
        assert!(PlattCalibrator::try_fit(&[(f64::NAN, true)]).is_err());
        assert!(PlattCalibrator::try_fit(&[(f64::INFINITY, false)]).is_err());
        let fallback = PlattCalibrator::fit(&[(f64::NAN, true), (1.0, false)]);
        assert_eq!(fallback, PlattCalibrator::default());

        let cal = PlattCalibrator { a: 2.0, b: -0.5 };
        assert_eq!(cal.predict_prob(f64::NAN), 0.0);
        assert_eq!(cal.predict_prob(f64::INFINITY), 1.0);
        assert_eq!(cal.predict_prob(f64::NEG_INFINITY), 0.0);

        let zero_slope = PlattCalibrator { a: 0.0, b: 0.0 };
        assert!((zero_slope.predict_prob(f64::INFINITY) - 0.5).abs() < 1e-12);

        let nan_ece = PlattCalibrator::expected_calibration_error(&[(f64::NAN, true)], 10);
        assert!(nan_ece.is_nan());

        let capped_ece =
            PlattCalibrator::expected_calibration_error(&[(0.5, true), (0.5, false)], usize::MAX);
        assert!(capped_ece.is_finite());
        assert!(capped_ece < 1e-12);
    }
}
