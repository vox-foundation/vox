// Prediction intent + generic `required_param` bonus (664-02). Env-reading `decide` calls are
// `#[file_serial]` so a concurrent test that sets `VOX_MODEL_FORCE` or the privacy override cannot
// leak into the selection asserted here.
use serial_test::file_serial;

use super::*;
use crate::models::select_predict::required_param_bonus;
use crate::models::spec::{ModelOperationalStatus, PricingSource};

fn local_spec(id: &str, provider_type: ProviderType) -> ModelSpec {
    ModelSpec {
        id: id.into(),
        canonical_slug: id.into(),
        provider: "test".into(),
        provider_type,
        max_tokens: 4096,
        cost_per_1k: 0.0,
        cost_per_1k_input: 0.0,
        cost_per_1k_output: 0.0,
        is_free: true,
        observed_cost_per_1k: None,
        strengths: vec![crate::models::StrengthTag::Generalist],
        capabilities: Default::default(),
        cache_creation_cost_per_1k: 0.0,
        cache_read_cost_per_1k: 0.0,
        supports_prompt_caching: false,
        // UserConfig is routing-eligible, so only the predict bonus is under test.
        pricing_source: PricingSource::UserConfig,
        supported_parameters: vec![],
    }
}

fn strong(id: &str) -> ModelSpec {
    let mut m = local_spec(id, ProviderType::VoxLocal);
    // The lead over an untagged peer: chat_predict is a cacheable workload (+0.5), less than the
    // predict bonus (1.0). The control test asserts the lead directly.
    m.supports_prompt_caching = true;
    m
}

fn tagged(id: &str, tag: &str) -> ModelSpec {
    let mut m = local_spec(id, ProviderType::VoxLocal);
    m.supported_parameters.push(tag.to_string());
    m
}

fn local_only(intent: SelectionIntent) -> ModelSelectionRequest {
    let mut req = ModelSelectionRequest::from_intent(intent);
    req.candidate_scope = CandidateScope::LocalOnly;
    req
}

#[test]
fn chat_predict_has_the_prediction_shape() {
    let i = SelectionIntent::chat_predict();
    assert_eq!(i.task, TaskCategory::Chat);
    assert_eq!(i.axes, SelectionAxes::FAST);
    assert_eq!(i.complexity, 2);
    assert_eq!(i.caller_hint, Some("chat-predict"));
    assert!(i.prefer_local);
    assert!(i.cacheable_workload);
    assert!(i.allow_free_in_performance_mode);
    assert_eq!(i.max_cost_usd_per_call, Some(0.002));
    assert_eq!(i.context_size_hint, Some(2048));
    assert_eq!(i.required_param, Some("predict"));
    assert_eq!(i.context_fill_ratio, None);
}

#[test]
fn ide_autocomplete_is_unchanged_and_stays_editor_fim() {
    let i = SelectionIntent::ide_autocomplete();
    assert_eq!(i.task, TaskCategory::CodeGen);
    assert_eq!(i.axes, SelectionAxes::FAST);
    assert_eq!(i.complexity, 3);
    assert_eq!(i.caller_hint, Some("ide-autocomplete"));
    assert!(i.prefer_local);
    assert_eq!(i.context_size_hint, None);
    assert_eq!(i.max_cost_usd_per_call, None);
    assert!(!i.cacheable_workload);
    assert!(!i.allow_free_in_performance_mode);
    assert_eq!(i.context_fill_ratio, None);
    assert_eq!(i.required_param, None);
}

#[test]
fn every_other_prebaked_intent_has_no_required_param() {
    let all = [
        SelectionIntent::for_task(TaskCategory::Chat),
        SelectionIntent::repair_loop(),
        SelectionIntent::research(),
        SelectionIntent::review(),
        SelectionIntent::nli_classifier(),
        SelectionIntent::snippet_triage(),
        SelectionIntent::claim_extraction(),
        SelectionIntent::ide_autocomplete(),
        SelectionIntent::plan_mode(),
        SelectionIntent::mermaid_repair(),
        SelectionIntent::context_condense(),
    ];
    for i in all {
        assert_eq!(i.required_param, None, "{:?}", i.caller_hint);
    }
}

#[test]
fn bonus_is_one_for_a_matching_tag_in_any_case_else_zero() {
    let intent = SelectionIntent::chat_predict();
    assert_eq!(required_param_bonus(&tagged("a", "predict"), &intent), 1.0);
    assert_eq!(required_param_bonus(&tagged("a", "PrEdIcT"), &intent), 1.0);
    assert_eq!(required_param_bonus(&tagged("a", "other"), &intent), 0.0);
    assert_eq!(required_param_bonus(&strong("a"), &intent), 0.0);
}

#[test]
fn bonus_is_zero_for_every_model_when_the_intent_names_no_param() {
    let intent = SelectionIntent::for_task(TaskCategory::Chat);
    assert_eq!(required_param_bonus(&tagged("a", "predict"), &intent), 0.0);
    assert_eq!(required_param_bonus(&strong("a"), &intent), 0.0);
}

#[test]
#[file_serial]
fn predict_tagged_local_beats_a_stronger_untagged_local_through_decide() {
    let mut registry = ModelRegistry::default();
    registry.register(strong("strong-local"));
    registry.register(tagged("predict-local", "predict"));
    let req = local_only(SelectionIntent::chat_predict());
    let picked = decide(&req, &registry).expect("a local model is chosen");
    assert_eq!(picked.outcome.model_id, "predict-local");
}

#[test]
#[file_serial]
fn without_the_predict_tag_the_stronger_local_wins() {
    // Control for the test above: the bonus, not the data, decides.
    let mut registry = ModelRegistry::default();
    registry.register(strong("strong-local"));
    registry.register(tagged("predict-local", "not-predict"));
    let req = local_only(SelectionIntent::chat_predict());
    // Premise: the untagged model really is the stronger one for this intent.
    assert!(
        score_for_intent(&strong("strong-local"), &req.intent)
            > score_for_intent(&tagged("predict-local", "not-predict"), &req.intent)
    );
    let picked = decide(&req, &registry).expect("a local model is chosen");
    assert_eq!(picked.outcome.model_id, "strong-local");
}

// ── Task 3: the selector fails closed for local-only prediction requests ───────────────────

fn cloud(id: &str) -> ModelSpec {
    let mut m = local_spec(id, ProviderType::OpenRouter);
    m.is_free = false;
    m.cost_per_1k = 0.001;
    m.cost_per_1k_input = 0.001;
    m.cost_per_1k_output = 0.001;
    m
}

/// Makes an OpenRouter key look present on this thread (so cloud models are not rejected for a
/// missing key, which would make every negative test below pass vacuously); restored on drop.
struct CloudKey;
impl CloudKey {
    fn present() -> Self {
        crate::models::key_guard::set_test_key_availability(Some(vec![ProviderType::OpenRouter]));
        Self
    }
}
impl Drop for CloudKey {
    fn drop(&mut self) {
        crate::models::key_guard::set_test_key_availability(None);
    }
}

/// Sets `VOX_MODEL_FORCE` and restores the prior value on drop.
struct Force(Option<String>);
#[allow(unsafe_code)]
impl Force {
    fn to(id: &str) -> Self {
        let prior = std::env::var("VOX_MODEL_FORCE").ok();
        // SAFETY: callers are #[file_serial]; the prior value is restored in Drop.
        unsafe { std::env::set_var("VOX_MODEL_FORCE", id) };
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE"]);
        Self(prior)
    }
}
#[allow(unsafe_code)]
impl Drop for Force {
    fn drop(&mut self) {
        // SAFETY: as in `to`.
        unsafe {
            match self.0.take() {
                Some(v) => std::env::set_var("VOX_MODEL_FORCE", v),
                None => std::env::remove_var("VOX_MODEL_FORCE"),
            }
        }
        vox_config::snapshot::bump(&["VOX_MODEL_FORCE"]);
    }
}

fn scoped(scope: CandidateScope) -> ModelSelectionRequest {
    let mut req = ModelSelectionRequest::from_intent(SelectionIntent::chat_predict());
    req.candidate_scope = scope;
    req
}

#[test]
#[file_serial]
fn a_cloud_only_registry_yields_nothing_for_a_local_only_request() {
    let _key = CloudKey::present();
    let mut registry = ModelRegistry::default();
    registry.register(cloud("vendor/cloud-a"));
    // Positive control: the same registry serves an unrestricted request, so the None below is
    // the scope's doing and not an empty or key-gated registry.
    let open =
        decide(&scoped(CandidateScope::AllProviders), &registry).expect("cloud is selectable");
    assert_eq!(open.selected_model, "vendor/cloud-a");
    assert!(decide(&scoped(CandidateScope::LocalOnly), &registry).is_none());
}

#[test]
#[file_serial]
fn a_forced_cloud_id_does_not_escape_a_local_only_request() {
    let _key = CloudKey::present();
    let mut registry = ModelRegistry::default();
    registry.register(cloud("vendor/cloud-a"));
    registry.register(tagged("predict-local", "predict"));
    let _force = Force::to("vendor/cloud-a");
    // Positive control: with no scope restriction the force is honored, so it is live.
    let open = decide(&scoped(CandidateScope::AllProviders), &registry).expect("forced pick");
    assert_eq!(open.selected_model, "vendor/cloud-a");
    // Local-only with a local model present: the forced cloud id must not win.
    let local = decide(&scoped(CandidateScope::LocalOnly), &registry).expect("a local model");
    assert_eq!(local.selected_model, "predict-local");
    // Local-only with only the cloud model: nothing, not the forced cloud id.
    let mut cloud_only = ModelRegistry::default();
    cloud_only.register(cloud("vendor/cloud-a"));
    assert!(decide(&scoped(CandidateScope::LocalOnly), &cloud_only).is_none());
}

#[test]
#[file_serial]
fn local_only_returns_the_local_model_and_cloud_only_the_cloud_one() {
    let _key = CloudKey::present();
    let mut registry = ModelRegistry::default();
    registry.register(tagged("predict-local", "predict"));
    registry.register(cloud("vendor/cloud-a"));
    let local = decide(&scoped(CandidateScope::LocalOnly), &registry).unwrap();
    assert_eq!(local.selected_model, "predict-local");
    let remote = decide(&scoped(CandidateScope::CloudOnly), &registry).unwrap();
    assert_eq!(remote.selected_model, "vendor/cloud-a");
}

#[test]
#[file_serial]
fn a_quarantined_predict_candidate_is_skipped() {
    let mut registry = ModelRegistry::default();
    registry.register(tagged("predict-local", "predict"));
    registry.register(local_spec("other-local", ProviderType::VoxLocal));
    // Control: routable, the tagged model wins.
    let ok = decide(&scoped(CandidateScope::LocalOnly), &registry).unwrap();
    assert_eq!(ok.selected_model, "predict-local");
    registry.set_operational_status("predict-local", ModelOperationalStatus::Outage);
    let skipped = decide(&scoped(CandidateScope::LocalOnly), &registry).unwrap();
    assert_eq!(skipped.selected_model, "other-local");
}

#[test]
#[file_serial]
fn a_selected_model_carries_the_predict_tag_whenever_one_is_registered() {
    let _key = CloudKey::present();
    let mut registry = ModelRegistry::default();
    registry.register(strong("strong-local"));
    registry.register(tagged("predict-local", "predict"));
    registry.register(cloud("vendor/cloud-a"));
    for scope in [CandidateScope::LocalOnly, CandidateScope::AllProviders] {
        let d = decide(&scoped(scope), &registry).unwrap();
        assert!(
            d.outcome
                .model_spec
                .supported_parameters
                .iter()
                .any(|p| p == "predict"),
            "{scope:?} picked {}",
            d.selected_model
        );
    }
}
