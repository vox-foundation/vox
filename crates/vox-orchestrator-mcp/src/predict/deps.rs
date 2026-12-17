//! Everything the three prediction tools depend on, in one value (664-08), so the production
//! tools and the tests run the same handler bodies over different hooks: the privacy
//! configuration, the tier runtime, the offline gate, the telemetry sink and the feedback
//! reporter. Production wires the real ones; tests inject loopback ones.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use vox_populi::mens::predict_offline;

use super::PredictKind;
use super::engine::{GateFn, SinkFn, default_deadline, production_gate};
use super::memo::Memo;
use super::model_check::ModelCheckCache;
use super::route::PredictPrivacyCfg;
use super::supersede::SupersedeRegistry;
use super::telemetry::{self, FeedbackOutcome};
use super::tier_runtime::TierRuntime;

/// Told what the user did with a shown prediction.
pub type FeedbackFn = dyn Fn(PredictKind, FeedbackOutcome) + Send + Sync;

static MEMO: LazyLock<Arc<Memo>> = LazyLock::new(|| Arc::new(Memo::new()));
static SUPERSEDE: LazyLock<Arc<SupersedeRegistry>> =
    LazyLock::new(|| Arc::new(SupersedeRegistry::new()));
static MODEL_CACHE: LazyLock<Arc<ModelCheckCache>> =
    LazyLock::new(|| Arc::new(ModelCheckCache::new()));

pub struct PredictDeps {
    pub privacy: PredictPrivacyCfg,
    /// Both the engine's tier hook and the status tool read this.
    pub runtime: TierRuntime,
    pub gate: Box<GateFn>,
    pub sink: Box<SinkFn>,
    pub feedback: Box<FeedbackFn>,
    /// The text of the offline result file the gate reads (`None`: no file); the status tool
    /// reports the recorded numbers from it.
    pub offline_text: Option<String>,
    /// Whole-request budget per kind.
    pub deadline: fn(PredictKind) -> Duration,
    pub memo: Arc<Memo>,
    pub supersede: Arc<SupersedeRegistry>,
    pub model_cache: Arc<ModelCheckCache>,
}

impl PredictDeps {
    /// The real hooks: the embedded offline gate, the process-wide tier runtime, the recorder.
    #[must_use]
    pub fn production() -> Self {
        // One read of the environment: the tier is keyed on the endpoint these predictions go to.
        let privacy = PredictPrivacyCfg::from_env();
        let runtime = TierRuntime::global().for_privacy(&privacy);
        Self {
            privacy,
            runtime,
            gate: Box::new(production_gate),
            sink: Box::new(telemetry::emit),
            feedback: Box::new(telemetry::emit_feedback),
            offline_text: Some(predict_offline::embedded().offline_text.to_string()),
            deadline: default_deadline,
            memo: MEMO.clone(),
            supersede: SUPERSEDE.clone(),
            model_cache: MODEL_CACHE.clone(),
        }
    }
}

#[cfg(test)]
static OVERRIDE: std::sync::Mutex<Option<Arc<PredictDeps>>> = std::sync::Mutex::new(None);

/// The deps the registered tools run with: production, or the test override when one is
/// installed (tests that install one are `#[serial]`).
pub fn current() -> Arc<PredictDeps> {
    #[cfg(test)]
    if let Some(d) = OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        return d;
    }
    Arc::new(PredictDeps::production())
}

/// Removes the test override on drop.
#[cfg(test)]
pub struct OverrideGuard;

#[cfg(test)]
impl Drop for OverrideGuard {
    fn drop(&mut self) {
        *OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// Make `handle_tool_call` run the prediction tools over `deps` until the guard drops.
#[cfg(test)]
pub fn install_override(deps: PredictDeps) -> OverrideGuard {
    *OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(deps));
    OverrideGuard
}
