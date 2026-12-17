//! Prediction-engine wire DTOs (664-08): the result of `vox_predict_complete` and the answer of
//! `vox_predict_status`, shared by the MCP handlers and the Tauri commands so each payload has
//! one shape. Field names are part of the Axis UI contract: do NOT rename.
//!
//! Closed fields only. The completion DTO carries the prediction itself (the one place text is
//! allowed, returned to the caller and never stored); the status DTO has no free-text field at
//! all, only slugs, counts, rates and milliseconds, and it never carries the endpoint URL.
use serde::{Deserialize, Serialize};

/// The result of one `vox_predict_complete` call. Optional fields are omitted when absent, so
/// the envelope bytes are exactly those of the hand-built JSON this type replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictCompleteDto {
    /// `ok`, `refused`, `superseded` or `empty`.
    pub status: String,
    /// `next_prompt`, `live_ghost` or `reply_chips`.
    pub kind: String,
    /// `local`, `cloud` or `memo` (only with `ok`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// `local-live` or `local-turn-end` (only with `ok`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u32>,
    /// `next_prompt` and `live_ghost`: the single line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// `reply_chips`: one to three short replies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chips: Option<Vec<String>>,
    /// The refusal slug (only with `refused`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The valid stored measurement behind the tier: counts and milliseconds only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeasurementDto {
    pub live_p95_ms: u32,
    pub turn_end_p95_ms: u32,
    pub n: u32,
    pub measured_at_unix_ms: u64,
}

/// The tracked budgets the host is judged against; `null` means no valid budget exists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetsDto {
    pub live_p95_ttft_ms: Option<u32>,
    pub turn_end_p95_ttft_ms: Option<u32>,
}

/// One recorded offline result. The rate is shown with `n` and the echo baseline beside it and
/// is never a threshold (D-664-3: the floor is record-only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfflineDto {
    pub n: u32,
    pub passed: u32,
    pub pass_rate: f64,
    pub echo_pass_rate: f64,
    /// `pass_rate` is above `echo_pass_rate`. `false` means the model does no better than
    /// repeating the last message, whatever `enabled` says.
    pub beats_echo: bool,
}

/// One kind's state: whether it is served now and, if not, why. `enabled` means the offline gate
/// is open AND this host's tier serves the kind; it says nothing about quality: the offline floor
/// is record-only, so read it with `offline` (the recorded rate, `n` and `beats_echo`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KindStatusDto {
    pub kind: String,
    pub enabled: bool,
    /// The offline gate alone, before the tier is considered.
    pub gate_open: bool,
    /// Always `record_only`: no minimum pass rate gates `enabled` (decision D-664-3).
    pub quality_floor: String,
    /// Why it is not served: the gate refusal slug, else the tier refusal slug (only when not enabled).
    pub refusal: Option<String>,
    /// The recorded offline result, when one exists.
    pub offline: Option<OfflineDto>,
}

/// What the recorded results are bound to. The endpoint's model list exposes only a model id, no
/// revision or digest, so the binding is to that id and the pinned revision is not checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelBindingDto {
    /// The model name the endpoint must list and every request carries.
    pub served_model: String,
    /// How it is checked: always `served_model_id` today.
    pub verified_by: String,
    /// `false`: the endpoint reports no revision or digest, so the pin is not verified.
    pub revision_verified: bool,
}

/// The answer of `vox_predict_status`: no prediction text, no draft, no endpoint URL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PredictStatusDto {
    /// `local-live`, `local-turn-end` or `off` (also when unmeasured).
    pub tier: String,
    /// `measured`, `over_budget`, `demoted` or `unmeasured_<why>`.
    pub tier_reason: String,
    pub measurement: Option<MeasurementDto>,
    pub budgets: BudgetsDto,
    /// `idle`, `running` or `backoff`.
    pub benchmark: String,
    /// The user's prediction cloud-fallback switch (never an argument of any prediction tool).
    pub cloud_fallback: bool,
    /// The recorded S1 verdict: `shared` or `dedicated`.
    pub sharing_verdict: String,
    /// `configured`, `dedicated_default` or `shared_chat`; never the URL itself.
    pub endpoint_source: String,
    /// The model the measurement and the offline results are bound to, and how far that is checked.
    pub model: ModelBindingDto,
    /// Exactly three entries, in `Kind::ALL` order.
    pub kinds: Vec<KindStatusDto>,
}
