//! Prediction (ghost text, next-prompt, reply chips) selector entry, kept out of `select.rs`.

use super::select::{SelectionAxes, SelectionIntent};
use super::spec::ModelSpec;
use vox_orchestrator_types::TaskCategory;

impl SelectionIntent {
    /// Intent for chat prediction. Local-first, cheap and cacheable, and asks for the registry
    /// key `predict` through [`SelectionIntent::required_param`]. Editor FIM stays on
    /// [`SelectionIntent::ide_autocomplete`]; the prediction engine never selects through it.
    #[must_use]
    pub fn chat_predict() -> Self {
        Self {
            axes: SelectionAxes::FAST,
            complexity: 2,
            context_size_hint: Some(2048),
            caller_hint: Some("chat-predict"),
            prefer_local: true,
            max_cost_usd_per_call: Some(0.002),
            cacheable_workload: true,
            allow_free_in_performance_mode: true,
            required_param: Some("predict"),
            ..Self::for_task(TaskCategory::Chat)
        }
    }
}

/// Score bonus (soft, never a filter) for a model whose `supported_parameters` holds the
/// intent's `required_param`, compared case-insensitively. 0.0 when the intent names none.
pub(super) fn required_param_bonus(m: &ModelSpec, intent: &SelectionIntent) -> f64 {
    match intent.required_param {
        Some(key)
            if m.supported_parameters
                .iter()
                .any(|p| p.eq_ignore_ascii_case(key)) =>
        {
            1.0
        }
        _ => 0.0,
    }
}
